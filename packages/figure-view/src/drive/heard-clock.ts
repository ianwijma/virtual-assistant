/**
 * The rate of the speech the device plays, in samples a second. The same as
 * `SPEECH_SAMPLE_RATE` in crates/protocol/src/audio.rs, which is not exported
 * to the generated TypeScript.
 */
export const VOICE_SAMPLE_RATE_HZ = 24000;

/**
 * Reports come every 100 ms while the speech plays and stop when all the
 * speech received is heard. The clock runs on from a report at most this long,
 * so it does not run on into silence.
 */
export const MAX_AHEAD_MS = 150;

/**
 * Where the device's own playback of the answer is, from its reports of how
 * much was heard, and the page's own clock between two reports. Within one
 * answer the position never goes back: reports arrive unevenly, so the clock
 * may have run ahead of the next report, and it then holds at the highest
 * position it has given.
 */
export class HeardSpeechClock {
  private samplesHeard = 0;
  private sampleRateHz = VOICE_SAMPLE_RATE_HZ;
  private reportedAtMs = 0;
  private reported = false;
  /** The highest position given since the answer began. */
  private floorSeconds = 0;

  /**
   * Take a report. Samples are counted from the start of each answer, so a
   * smaller count than the last is a new answer: it is taken as it is and the
   * floor starts again.
   */
  report(samplesHeard: number, sampleRateHz: number, nowMs: number): void {
    if (this.reported && samplesHeard < this.samplesHeard) {
      this.floorSeconds = 0;
    }
    this.samplesHeard = samplesHeard;
    this.sampleRateHz = sampleRateHz;
    this.reportedAtMs = nowMs;
    this.reported = true;
  }

  /**
   * Seconds of the answer heard now, or null when nothing is playing. Never
   * less than an earlier position of the same answer.
   */
  positionSeconds(nowMs: number): number | null {
    if (!this.reported) return null;
    const aheadMs = Math.min(
      Math.max(0, nowMs - this.reportedAtMs),
      MAX_AHEAD_MS,
    );
    const computed = this.samplesHeard / this.sampleRateHz + aheadMs / 1000;
    this.floorSeconds = Math.max(computed, this.floorSeconds);
    return this.floorSeconds;
  }

  /**
   * Whether speech is heard now, as far as the reports tell. Not when the next
   * report is late: the speech waits for more sound, or the connection is lost.
   */
  isRunning(nowMs: number): boolean {
    return this.reported && nowMs - this.reportedAtMs < MAX_AHEAD_MS;
  }

  /** Playback stopped or the reply ended. */
  clear(): void {
    this.reported = false;
    this.floorSeconds = 0;
  }
}
