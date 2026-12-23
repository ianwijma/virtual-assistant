/// <reference types="node" />
// Judges a recording of the sounds proof from the samples, not from logs: how
// many sounds, how long, which main frequency, and whether one of the app's own
// WAVs is in it (normalized cross-correlation with that WAV).
//
//   bun scripts/sounds-recording.ts <recording.wav> <name=reference.wav>...
//
// prints one JSON object. The null sink's monitor is digital silence when
// nothing plays, so a frame above SILENCE is sound.
import { spawnSync } from "node:child_process";

const RATE = 16000;
/** The RMS of a 10 ms frame above which it is sound (the WAVs peak at 0.05). */
const SILENCE = 0.002;
/** A gap shorter than this does not end a sound. */
const GAP_FRAMES = 15;
const FRAME = RATE / 100;
/** The correlation from which a recording holds that WAV. */
export const MATCH = 0.8;

export type Segment = { start: number; seconds: number; frequency: number };
export type Match = { at: number; correlation: number };
export type Analysis = {
  seconds: number;
  peak: number;
  segments: Segment[];
  matches: Record<string, Match[]>;
};

/** Mono 16 kHz samples of any audio file. */
export function decode(file: string): Float32Array {
  const result = spawnSync(
    "ffmpeg",
    [
      "-loglevel",
      "error",
      "-i",
      file,
      "-f",
      "f32le",
      "-ac",
      "1",
      "-ar",
      String(RATE),
      "-",
    ],
    { maxBuffer: 1 << 30 },
  );
  if (result.status !== 0)
    throw new Error(`ffmpeg could not read ${file}: ${result.stderr}`);
  const bytes = result.stdout;
  return new Float32Array(
    bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.length),
  );
}

/** The strongest frequency (Hz) of the samples, by a Goertzel scan. */
export function mainFrequency(samples: Float32Array): number {
  let best = 0;
  let bestPower = -1;
  for (let hz = 200; hz <= 3000; hz += 10) {
    const coefficient = 2 * Math.cos((2 * Math.PI * hz) / RATE);
    let s1 = 0;
    let s2 = 0;
    for (let i = 0; i < samples.length; i += 1) {
      const s0 = samples[i] + coefficient * s1 - s2;
      s2 = s1;
      s1 = s0;
    }
    const power = s1 * s1 + s2 * s2 - coefficient * s1 * s2;
    if (power > bestPower) {
      bestPower = power;
      best = hz;
    }
  }
  return best;
}

function segments(samples: Float32Array): Segment[] {
  const frames = Math.floor(samples.length / FRAME);
  const active: boolean[] = [];
  for (let f = 0; f < frames; f += 1) {
    let sum = 0;
    for (let i = f * FRAME; i < (f + 1) * FRAME; i += 1)
      sum += samples[i] * samples[i];
    active.push(Math.sqrt(sum / FRAME) > SILENCE);
  }
  const found: Segment[] = [];
  let start = -1;
  let last = -1;
  const close = () => {
    if (start < 0) return;
    const part = samples.subarray(start * FRAME, (last + 1) * FRAME);
    found.push({
      start: start / 100,
      seconds: (last + 1 - start) / 100,
      frequency: mainFrequency(part),
    });
    start = -1;
  };
  for (let f = 0; f < frames; f += 1) {
    if (active[f]) {
      if (start < 0) start = f;
      last = f;
    } else if (start >= 0 && f - last > GAP_FRAMES) {
      close();
    }
  }
  close();
  return found;
}

/** Normalized cross-correlation peaks of `reference` in `samples`, at least 0.4 s apart. */
function correlate(samples: Float32Array, reference: Float32Array): Match[] {
  const n = reference.length;
  if (samples.length < n) return [];
  let referenceNorm = 0;
  for (const value of reference) referenceNorm += value * value;
  referenceNorm = Math.sqrt(referenceNorm);
  const squares = new Float64Array(samples.length + 1);
  for (let i = 0; i < samples.length; i += 1)
    squares[i + 1] = squares[i] + samples[i] * samples[i];
  const lags = samples.length - n + 1;
  const score = new Float32Array(lags);
  for (let lag = 0; lag < lags; lag += 1) {
    const energy = squares[lag + n] - squares[lag];
    if (energy < 1e-6) continue;
    let dot = 0;
    for (let i = 0; i < n; i += 1) dot += samples[lag + i] * reference[i];
    score[lag] = dot / (Math.sqrt(energy) * referenceNorm);
  }
  const peaks: Match[] = [];
  const apart = Math.round(0.4 * RATE);
  for (let lag = 0; lag < lags; lag += 1) {
    if (score[lag] < 0.5) continue;
    const previous = peaks[peaks.length - 1];
    const at = lag / RATE;
    if (previous && lag - previous.at * RATE < apart) {
      if (score[lag] > previous.correlation)
        peaks[peaks.length - 1] = { at, correlation: score[lag] };
    } else {
      peaks.push({ at, correlation: score[lag] });
    }
  }
  return peaks;
}

export function analyse(
  recording: string,
  references: Record<string, string>,
): Analysis {
  const samples = decode(recording);
  let peak = 0;
  for (const value of samples) peak = Math.max(peak, Math.abs(value));
  const matches: Record<string, Match[]> = {};
  for (const [name, file] of Object.entries(references))
    matches[name] = correlate(samples, decode(file));
  return {
    seconds: samples.length / RATE,
    peak,
    segments: segments(samples),
    matches,
  };
}

if (import.meta.main) {
  const [recording, ...pairs] = process.argv.slice(2);
  if (!recording)
    throw new Error(
      "usage: sounds-recording.ts <recording.wav> <name=reference.wav>...",
    );
  const references = Object.fromEntries(
    pairs.map((pair) => pair.split("=") as [string, string]),
  );
  console.log(JSON.stringify(analyse(recording, references)));
}
