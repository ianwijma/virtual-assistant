// The sound of the page as frames for the core, and back. Plain arithmetic: it
// runs in the audio worklet, and in a test.

/** The microphone's sound on the wire (crates/protocol/src/audio.rs). */
const MICROPHONE_RATE = 16_000;
const MICROPHONE_FRAME_SAMPLES = 320;
/** The speech on the wire. */
const SPEECH_RATE = 24_000;

/** Zero crossings of the filter on each side. */
const FILTER_REACH = 16;

/**
 * Changes the rate of a sound that comes in pieces. What the lower rate cannot
 * hold is filtered out first, so that it does not come back as another tone.
 */
export class Resampler {
  /** Input samples for one output sample. */
  private readonly step: number;
  private readonly cutoff: number;
  /** Input samples the filter looks at on each side. */
  private readonly reach: number;
  private kept: Float32Array;
  /** Where the next output sample lies in `kept`. */
  private next: number;

  constructor(fromRate: number, toRate: number) {
    this.step = fromRate / toRate;
    this.cutoff = Math.min(1, toRate / fromRate) * 0.95;
    this.reach = Math.ceil(FILTER_REACH / this.cutoff);
    this.kept = new Float32Array(this.reach);
    this.next = this.reach;
  }

  push(sound: Float32Array): Float32Array {
    const input = new Float32Array(this.kept.length + sound.length);
    input.set(this.kept);
    input.set(sound, this.kept.length);
    const output: number[] = [];
    while (this.next + this.reach < input.length) {
      output.push(this.sampleAt(input, this.next));
      this.next += this.step;
    }
    const done = Math.max(0, Math.floor(this.next) - this.reach);
    this.kept = input.slice(done);
    this.next -= done;
    return Float32Array.from(output);
  }

  private sampleAt(input: Float32Array, place: number) {
    let sum = 0;
    const last = Math.floor(place + this.reach);
    for (let i = Math.ceil(place - this.reach); i <= last; i++) {
      sum += (input[i] ?? 0) * this.weight(i - place);
    }
    return sum;
  }

  /** A sinc under a Hann window. */
  private weight(distance: number) {
    const turn = Math.PI * this.cutoff * distance;
    const sinc = turn === 0 ? 1 : Math.sin(turn) / turn;
    const window = 0.5 + 0.5 * Math.cos((Math.PI * distance) / this.reach);
    return this.cutoff * sinc * window;
  }
}

/** Cuts the microphone's sound into frames for the core. */
export class MicrophoneFrames {
  private readonly resampler: Resampler;
  private frame = new DataView(new ArrayBuffer(MICROPHONE_FRAME_SAMPLES * 2));
  private filled = 0;

  constructor(
    rate: number,
    private readonly onFrame: (frame: ArrayBuffer) => void,
  ) {
    this.resampler = new Resampler(rate, MICROPHONE_RATE);
  }

  push(sound: Float32Array) {
    for (const level of this.resampler.push(sound)) {
      const sample = Math.round(Math.max(-1, Math.min(1, level)) * 32_767);
      this.frame.setInt16(this.filled * 2, sample, true);
      this.filled++;
      if (this.filled < MICROPHONE_FRAME_SAMPLES) continue;
      this.onFrame(this.frame.buffer as ArrayBuffer);
      this.frame = new DataView(new ArrayBuffer(MICROPHONE_FRAME_SAMPLES * 2));
      this.filled = 0;
    }
  }
}

/** The speech that still has to be played, and how much of it was. */
export class SpeechQueue {
  private resampler: Resampler;
  private waiting: Float32Array[] = [];
  /** Samples of the first piece that were played. */
  private played = 0;
  private playedInRound = 0;
  private receivedInRound = 0;

  constructor(private readonly rate: number) {
    this.resampler = new Resampler(SPEECH_RATE, rate);
  }

  get isEmpty() {
    return this.waiting.length === 0;
  }

  /** Samples of speech that were heard since the last `clear`. */
  get heardSamples() {
    // The filter holds a few samples back, which no ear misses.
    if (this.isEmpty) return this.receivedInRound;
    const heard = Math.floor((this.playedInRound * SPEECH_RATE) / this.rate);
    return Math.min(heard, this.receivedInRound);
  }

  /** One frame of speech from the core. */
  add(bytes: Uint8Array) {
    const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    const sound = new Float32Array(bytes.byteLength / 2);
    for (let i = 0; i < sound.length; i++) {
      sound[i] = view.getInt16(i * 2, true) / 32_768;
    }
    this.receivedInRound += sound.length;
    const piece = this.resampler.push(sound);
    if (piece.length > 0) this.waiting.push(piece);
  }

  /** Fill `output` with what comes next, and silence after it. */
  play(output: Float32Array) {
    let filled = 0;
    while (filled < output.length) {
      const piece = this.waiting[0];
      if (!piece) break;
      const part = piece.subarray(
        this.played,
        this.played + output.length - filled,
      );
      output.set(part, filled);
      filled += part.length;
      this.played += part.length;
      if (this.played === piece.length) {
        this.waiting.shift();
        this.played = 0;
      }
    }
    this.playedInRound += filled;
    output.fill(0, filled);
  }

  clear() {
    this.resampler = new Resampler(SPEECH_RATE, this.rate);
    this.waiting = [];
    this.played = 0;
    this.playedInRound = 0;
    this.receivedInRound = 0;
  }
}
