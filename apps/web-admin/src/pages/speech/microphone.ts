// What the admin says into the browser's microphone, for the tests of the Speech page.

import type { AudioFrame } from "@heem/bridge";

// The sound of a microphone: mono 16-bit at 16 kHz (crates/protocol/src/audio.rs).
const SAMPLE_RATE = 16_000;
const FRAME_SAMPLES = 320;

/**
 * The longest recording: long enough for a sentence, and all the server takes
 * (apps/server/src/admin/speech.rs).
 */
const LONGEST_MS = 8000;
const LONGEST_FRAMES = LONGEST_MS / 20;

/**
 * Listens until `stop` is aborted, or for 8 seconds, and gives what was said. When `leave`
 * is aborted the microphone closes at once, the recording is thrown away and it rejects.
 */
export type Microphone = (signals: {
  stop: AbortSignal;
  leave: AbortSignal;
}) => Promise<AudioFrame[]>;

/** The words for a microphone that cannot be used. */
function problemOf(error: unknown): string {
  const name = error instanceof DOMException ? error.name : "";
  if (name === "NotAllowedError")
    return "The browser may not use the microphone. Allow it for this page.";
  if (name === "NotFoundError") return "This computer has no microphone.";
  return "The microphone does not work now.";
}

/** Cuts sound into frames; the last one is filled up with silence. */
export function framesOf(sound: Float32Array): AudioFrame[] {
  const frames: AudioFrame[] = [];
  for (
    let from = 0;
    from < sound.length && frames.length < LONGEST_FRAMES;
    from += FRAME_SAMPLES
  ) {
    const samples = new Array<number>(FRAME_SAMPLES).fill(0);
    sound.subarray(from, from + FRAME_SAMPLES).forEach((level, index) => {
      samples[index] = Math.round(Math.max(-1, Math.min(1, level)) * 32767);
    });
    frames.push({ samples });
  }
  return frames;
}

/** A recording of the browser as mono sound at the rate of a microphone frame. */
async function decode(recording: Blob): Promise<Float32Array> {
  // It decodes to its own rate, and mixes to mono.
  const context = new OfflineAudioContext(1, 1, SAMPLE_RATE);
  const buffer = await context.decodeAudioData(await recording.arrayBuffer());
  const mono = new OfflineAudioContext(
    1,
    Math.max(1, Math.ceil(buffer.duration * SAMPLE_RATE)),
    SAMPLE_RATE,
  );
  const source = mono.createBufferSource();
  source.buffer = buffer;
  source.connect(mono.destination);
  source.start();
  return (await mono.startRendering()).getChannelData(0);
}

const close = (stream: MediaStream) => {
  for (const track of stream.getTracks()) track.stop();
};

/** Records until `stop`; the recording is lost when `leave` comes first. */
async function record(
  stream: MediaStream,
  stop: AbortSignal,
  leave: AbortSignal,
): Promise<Blob> {
  const recorder = new MediaRecorder(stream);
  const pieces: Blob[] = [];
  recorder.ondataavailable = (event) => pieces.push(event.data);
  const ended = new Promise<void>((resolve, reject) => {
    recorder.onstop = () => resolve();
    recorder.onerror = () => reject(new Error(problemOf(undefined)));
  });
  const end = () => {
    if (recorder.state !== "inactive") recorder.stop();
  };
  recorder.start();
  const timer = setTimeout(end, LONGEST_MS);
  stop.addEventListener("abort", end, { once: true });
  leave.addEventListener("abort", end, { once: true });
  // It may have been stopped while the browser asked for permission.
  if (stop.aborted) end();
  try {
    await ended;
  } finally {
    clearTimeout(timer);
    stop.removeEventListener("abort", end);
    leave.removeEventListener("abort", end);
  }
  leave.throwIfAborted();
  return new Blob(pieces, { type: recorder.mimeType });
}

export const browserMicrophone: Microphone = async ({ stop, leave }) => {
  leave.throwIfAborted();
  let stream: MediaStream;
  try {
    stream = await navigator.mediaDevices.getUserMedia({ audio: true });
  } catch (error) {
    throw new Error(problemOf(error));
  }
  // At once, not only when the recorder has come to its end.
  const closeNow = () => close(stream);
  leave.addEventListener("abort", closeNow, { once: true });
  try {
    leave.throwIfAborted();
    return framesOf(await decode(await record(stream, stop, leave)));
  } finally {
    leave.removeEventListener("abort", closeNow);
    close(stream);
  }
};
