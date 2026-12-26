/**
 * Samples one loudness value stands for: 20 ms. The same as `FRAME_SAMPLES` in
 * crates/protocol/src/audio.rs, which is not exported to the generated
 * TypeScript.
 */
const SAMPLES_PER_VALUE = 320;

/**
 * How loud the speech is that the device plays, from its last
 * `voice.speech_loudness`: the values around the place that is heard now. Each
 * message replaces the one before it.
 */
export class HeardLoudness {
  private fromSample = 0;
  private values: readonly number[] = [];

  report(fromSample: number, values: readonly number[]): void {
    this.fromSample = fromSample;
    this.values = values;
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
