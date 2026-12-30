// What the microphone of each page hears: one round of a room, which repeats.
// First the wake phrase with a question, then silence for the answer, then people
// who talk to each other, then silence again.

/** What a microphone frame holds: 20 ms at 16 kHz (crates/protocol/src/audio.rs). */
export const FRAME_SAMPLES = 320;
export const FRAME_MS = 20;
const MICROPHONE_RATE = 16_000;
const SPEECH_RATE = 24_000;

export const ROUND_S = 40;
/** From the start of the wake phrase to the start of the talk. */
const TALK_AFTER_S = 16;
const PAUSE_IN_TALK_S = 0.8;
const FIRST_PHRASE_S = 3;
/**
 * Between the phrases of two pages. Of devices that hear the same wake word
 * within 0.2 seconds only one answers, so no two rooms say it together.
 */
const PAGES_APART_S = 4;

/** Louder than this is speech, for finding where a sentence ends. */
const SPEECH_LEVEL = 330;
/** A room is never quite silent: about 65 dB under the loudest sound. */
const ROOM_NOISE = 20;

/** The speech at the rate of a microphone, without what it could not hold. */
function toMicrophoneRate(speech: number[]): number[] {
  const step = SPEECH_RATE / MICROPHONE_RATE;
  const cutoff = (2 * 7000) / SPEECH_RATE;
  const reach = 16;
  return Array.from({ length: Math.floor(speech.length / step) }, (_, n) => {
    const center = n * step;
    let sum = 0;
    for (let i = Math.ceil(center - reach); i <= center + reach; i++) {
      const x = i - center;
      const angle = Math.PI * cutoff * x;
      const sinc = angle === 0 ? 1 : Math.sin(angle) / angle;
      const window = 0.5 + 0.5 * Math.cos((Math.PI * x) / reach);
      sum += (speech[i] ?? 0) * cutoff * sinc * window;
    }
    return Math.max(-32768, Math.min(32767, Math.round(sum)));
  });
}

/** What the server's voice said, as a microphone hears it, without silence around it. */
export function asHeard(speech: number[]): number[] {
  const samples = toMicrophoneRate(speech);
  const isLoud = (sample: number) => Math.abs(sample) > SPEECH_LEVEL;
  const from = samples.findIndex(isLoud);
  if (from < 0) throw new Error("the voice said nothing");
  const silenceAfter = [...samples].reverse().findIndex(isLoud);
  return samples.slice(from, samples.length - silenceAfter);
}

/** Noise that is the same in each run. */
function quietRoom(sampleCount: number): Int16Array<ArrayBuffer> {
  let seed = 1;
  return Int16Array.from({ length: sampleCount }, () => {
    seed = (seed * 48_271) % 2_147_483_647;
    return Math.round((seed / 2_147_483_647 - 0.5) * 2 * ROOM_NOISE);
  });
}

const bytesOf = (samples: Int16Array<ArrayBuffer>) =>
  new Uint8Array(samples.buffer);

export interface Room {
  /** The frame of this number since the start, as the page's core sends it. */
  frame(index: number): Uint8Array<ArrayBuffer>;
  /** In seconds since the start. */
  phrases: { startS: number; endS: number; talkStartS: number }[];
}

/** A room of `rounds` rounds. The first phrase of page 0 comes first. */
export function talkingRoom(
  page: number,
  rounds: number,
  phrases: number[][],
  talk: number[][],
): Room {
  const phraseAtS = FIRST_PHRASE_S + page * PAGES_APART_S;
  const samplesPerRound = ROUND_S * MICROPHONE_RATE;
  const sound = quietRoom(rounds * samplesPerRound);
  /** At the end it goes on at the start, so every room has all of its sound. */
  const put = (samples: number[], atS: number) => {
    const from = Math.round(atS * MICROPHONE_RATE);
    samples.forEach((sample, index) => {
      sound[(from + index) % sound.length] = sample;
    });
  };
  const said = Array.from({ length: rounds }, (_, round) => {
    const phrase = phrases[(page + round) % phrases.length] ?? [];
    const startS = round * ROUND_S + phraseAtS;
    put(phrase, startS);
    const talkStartS = startS + TALK_AFTER_S;
    let atS = talkStartS;
    for (const sentence of talk) {
      put(sentence, atS);
      atS += sentence.length / MICROPHONE_RATE + PAUSE_IN_TALK_S;
    }
    if (atS > startS + ROUND_S) throw new Error("the talk is too long");
    return {
      startS,
      endS: startS + phrase.length / MICROPHONE_RATE,
      talkStartS,
    };
  });
  return { ...roomOf(sound), phrases: said };
}

/** A room in which nobody says a thing. */
export const silentRoom = (): Room => ({
  ...roomOf(quietRoom(10 * MICROPHONE_RATE)),
  phrases: [],
});

/** One sentence, and then silence. */
export function roomWith(sentence: number[], seconds: number): Room {
  const sound = quietRoom(seconds * MICROPHONE_RATE);
  sound.set(sentence, FRAME_SAMPLES);
  return { ...roomOf(sound), phrases: [] };
}

function roomOf(sound: Int16Array<ArrayBuffer>) {
  const bytes = bytesOf(sound);
  const frames = Math.floor(sound.length / FRAME_SAMPLES);
  const frameBytes = FRAME_SAMPLES * 2;
  return {
    frame: (index: number) => {
      const at = (index % frames) * frameBytes;
      return bytes.subarray(at, at + frameBytes);
    },
  };
}
