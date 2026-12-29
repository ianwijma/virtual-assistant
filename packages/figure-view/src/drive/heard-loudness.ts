/**
 * Samples one loudness value stands for: 20 ms. The same as
 * `SPEECH_FRAME_SAMPLES` in crates/protocol/src/audio.rs, which is not exported
 * to the generated TypeScript.
 */
const SAMPLES_PER_VALUE = 480;

/**
 * How loud the speech is that the device plays, from its last
 * `voice.speech_loudness`: the values around the place that is heard now. Each
 * message replaces the one before it.
 */
export class HeardLoudness {
  private fromSample = 0;
  private values: readonly number[] = [];
  /** Up to where speech had come, in samples of the answer. Kept by `clear`. */
  private endSample = 0;

  report(fromSample: number, values: readonly number[]): void {
    this.fromSample = fromSample;
    this.values = values;
    this.endSample = fromSample + values.length * SAMPLES_PER_VALUE;
  }

  /**
   * Whether a stop at this place cut the speech: there was more to hear. The
   * device reports a stop after every answer, also after one heard to its end.
   * The last value may stand for less than 20 ms, so a little is let go.
   */
  isCutAt(samplesHeard: number): boolean {
    return this.endSample > samplesHeard + 2 * SAMPLES_PER_VALUE;
  }

  /**
   * The loudness of the 20 ms that ended about `positionSeconds` into the
   * answer. 0 where nothing is known: no speech has come for that place.
   */
  at(positionSeconds: number, sampleRateHz: number): number {
    // The middle of the 20 ms before the position.
    const sample = positionSeconds * sampleRateHz - SAMPLES_PER_VALUE / 2;
    const index = Math.floor((sample - this.fromSample) / SAMPLES_PER_VALUE);
    return this.values[index] ?? 0;
  }

  /** Playback stopped or the reply ended. */
  clear(): void {
    this.values = [];
  }
}
