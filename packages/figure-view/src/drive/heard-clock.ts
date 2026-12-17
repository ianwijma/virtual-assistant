/**
 * The rate of the speech the device plays, in samples a second. The same as
 * `SAMPLE_RATE` in crates/protocol/src/audio.rs, which is not exported to the
 * generated TypeScript.
 */
export const VOICE_SAMPLE_RATE_HZ = 16000;

/**
 * Reports come every 100 ms while the speech plays and stop when all the
 * speech received is heard. The clock runs on from a report at most this long,
 * so it does not run on into silence.
 */
export const MAX_AHEAD_MS = 150;

/**
 * Where the device's own playback of the answer is, from its reports of how
 * much was heard, and the page's own clock between two reports.
 */
export class HeardSpeechClock {
  private samplesHeard = 0;
  private sampleRateHz = VOICE_SAMPLE_RATE_HZ;
  private reportedAtMs = 0;
  private reported = false;

  /**
   * Take a report. Samples are counted from the start of each answer, so a
   * smaller count than the last is a new answer and is taken as it is.
   */
  report(samplesHeard: number, sampleRateHz: number, nowMs: number): void {
    this.samplesHeard = samplesHeard;
    this.sampleRateHz = sampleRateHz;
    this.reportedAtMs = nowMs;
    this.reported = true;
  }

  /** Seconds of the answer heard now, or null when nothing is playing. */
  positionSeconds(nowMs: number): number | null {
    if (!this.reported) return null;
    const aheadMs = Math.min(
      Math.max(0, nowMs - this.reportedAtMs),
      MAX_AHEAD_MS,
    );
    return this.samplesHeard / this.sampleRateHz + aheadMs / 1000;
  }

  /** Playback stopped or the reply ended. */
  clear(): void {
    this.reported = false;
  }
}
