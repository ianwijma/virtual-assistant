import { expect, test } from "vitest";
import { MicrophoneFrames, SpeechQueue } from "./soundFrames";

/** A tone of this many samples, in pieces as the audio thread gives them. */
function* tone(hertz: number, rate: number, samples: number) {
  for (let from = 0; from < samples; from += 128) {
    yield Float32Array.from({ length: Math.min(128, samples - from) }, (_, i) =>
      Math.sin((2 * Math.PI * hertz * (from + i)) / rate),
    );
  }
}

const loudness = (samples: number[]) =>
  Math.sqrt(samples.reduce((sum, s) => sum + s * s, 0) / samples.length);

/** One second of a tone in the microphone, as the core gets it. */
function heardByCore(hertz: number, rate: number) {
  const frames: ArrayBuffer[] = [];
  const microphone = new MicrophoneFrames(rate, (frame) => frames.push(frame));
  for (const piece of tone(hertz, rate, rate)) microphone.push(piece);
  const samples = frames.flatMap((frame) =>
    Array.from(new Int16Array(frame), (sample) => sample / 32_767),
  );
  return { frames, samples };
}

test.each([44_100, 48_000])(
  "the microphone at %i Hz becomes frames of 20 ms",
  (rate) => {
    const speech = heardByCore(440, rate);
    expect(speech.frames.every((frame) => frame.byteLength === 640)).toBe(true);
    // One second is 50 frames. The filter holds the last part back.
    expect(speech.frames.length).toBe(49);
    expect(loudness(speech.samples.slice(320))).toBeCloseTo(Math.SQRT1_2, 1);
    // Too high for the lower rate: it must not come back as another tone.
    expect(loudness(heardByCore(11_000, rate).samples)).toBeLessThan(0.02);
  },
);

test("the speech queue counts what is heard, to the last sample", () => {
  const queue = new SpeechQueue(48_000);
  const frame = new Uint8Array(new Int16Array(480).fill(16_384).buffer);
  queue.add(frame);
  queue.add(frame);
  const output = new Float32Array(960);
  queue.play(output);
  expect(output[500]).toBeCloseTo(0.5, 1);
  expect(queue.heardSamples).toBe(480);
  queue.play(output);
  expect(queue.isEmpty).toBe(true);
  expect(queue.heardSamples).toBe(960);

  // Stopped: what is left goes, and the count starts again.
  queue.add(frame);
  queue.clear();
  queue.play(output);
  expect(output.every((sample) => sample === 0)).toBe(true);
  expect(queue.heardSamples).toBe(0);
});
