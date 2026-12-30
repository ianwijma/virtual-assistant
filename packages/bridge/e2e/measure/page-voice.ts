// What a household page does with sound: it sends its microphone in real time,
// and says how much of the speech was heard, as the page's core does. No sound is
// played, so the output has no delay.
import type { DeviceState, VoiceState } from "../../src/types/protocol";
import type { Connection } from "./connection";
import { FRAME_MS, type Room } from "./room-sound";

const SPEECH_SAMPLES_PER_MS = 24;
/** 20 ms at 24 kHz (crates/protocol/src/audio.rs). */
const SPEECH_FRAME_SAMPLES = 480;
const TICK_MS = 20;
const TICKS_PER_REPORT = 5;

/** What the device goes to from its rest when its wake phrase was heard. */
const isCalled = (state: DeviceState) =>
  state === "listening" || state === "thinking";

/** The phases and the reports are those of crates/bridge/src/playback.rs. */
export class PageVoice {
  /**
   * When the device was called, on the clock of `performance.now()`: the first
   * message of each conversation.
   */
  readonly wakes: number[] = [];
  private state: DeviceState = "idle";
  private phase: "idle" | "playing" | "drained" | "held" = "idle";
  /** Samples of this answer. */
  private received = 0;
  private heard = 0;
  private heardAtMs = 0;
  private ticksSinceReport = 0;
  /** Speech came after silence: its first report does not wait. */
  private soundStarts = false;
  private readonly timer: ReturnType<typeof setInterval>;

  constructor(readonly connection: Connection) {
    connection.onSpeech = (samples) => this.onSpeech(samples);
    connection.listen(({ type, body }) => {
      if (type === "voice.state") this.onState((body as VoiceState).state);
    });
    this.timer = setInterval(() => this.tick(), TICK_MS);
  }

  /** It is in no conversation now. */
  get isIdle() {
    return this.state === "idle";
  }

  private onSpeech(samples: number) {
    if (this.phase === "idle") {
      this.received = 0;
      this.heard = 0;
    }
    if (this.phase !== "playing") {
      this.soundStarts = true;
      this.heardAtMs = performance.now();
    }
    this.received += samples;
    this.phase = "playing";
  }

  private onState(state: DeviceState) {
    if (this.state === "idle" && isCalled(state)) {
      this.wakes.push(performance.now());
    }
    this.state = state;
    if (state === "speaking") {
      if (this.phase === "held") {
        this.phase = "drained";
        this.ticksSinceReport = 0;
      }
      return;
    }
    if (this.phase === "playing" || this.phase === "drained") {
      this.hear();
      this.tellPlayed(true);
      this.phase = state === "listening" ? "held" : "idle";
      // A resumed answer goes on from the start of a frame. What was not heard yet
      // is dropped, and comes again.
      this.heard -= this.heard % SPEECH_FRAME_SAMPLES;
      this.received = this.heard;
      this.ticksSinceReport = 0;
    } else if (this.phase === "held" && state !== "listening") {
      this.phase = "idle";
    }
  }

  /** Move on in the speech for as long as it was played. */
  private hear() {
    if (this.phase !== "playing") return;
    const now = performance.now();
    const played = Math.round((now - this.heardAtMs) * SPEECH_SAMPLES_PER_MS);
    this.heard = Math.min(this.received, this.heard + played);
    this.heardAtMs = now;
  }

  private tick() {
    if (this.phase !== "playing") return;
    const heardBefore = this.heard;
    this.hear();
    if (this.heard >= this.received) {
      this.phase = "drained";
      this.ticksSinceReport = 0;
      this.tellPlayed(false);
      return;
    }
    this.ticksSinceReport += 1;
    const isFirstHeard = this.soundStarts && this.heard > heardBefore;
    if (isFirstHeard || this.ticksSinceReport >= TICKS_PER_REPORT) {
      this.soundStarts = false;
      this.ticksSinceReport = 0;
      this.tellPlayed(false);
    }
  }

  private tellPlayed(hasStopped: boolean) {
    this.connection.send("voice.played", {
      samples_played: this.heard,
      output_delay_ms: 0,
      playback_stopped: hasStopped,
    });
  }

  close() {
    clearInterval(this.timer);
    this.connection.close();
  }
}

export interface Heard {
  /** For each page, when each of its frames was really sent. */
  sentAtMs: number[][];
  /** The most that a frame was sent too late. */
  senderLateMs: number;
  /** The most that waited in one socket. */
  waitingBytes: number;
}

/** Every page hears its room for this long, in real time. */
export async function hear(
  pages: { voice: PageVoice; room: Room }[],
  seconds: number,
): Promise<Heard> {
  const frames = Math.round((seconds * 1000) / FRAME_MS);
  const startedAtMs = performance.now();
  let senderLateMs = 0;
  let waitingBytes = 0;
  // The frames of the pages do not come at the same moment.
  const next = pages.map((page, index) => ({
    ...page,
    shiftMs: (index * FRAME_MS) / pages.length,
    sentAtMs: [] as number[],
  }));
  await new Promise<void>((resolve, reject) => {
    const timer = setInterval(() => {
      for (const { voice, room, shiftMs, sentAtMs } of next) {
        while (sentAtMs.length < frames) {
          const index = sentAtMs.length;
          // A frame can be sent once its 20 ms are over.
          const dueMs = startedAtMs + shiftMs + (index + 1) * FRAME_MS;
          const now = performance.now();
          if (dueMs > now) break;
          voice.connection.sendSound(room.frame(index));
          sentAtMs.push(now);
          senderLateMs = Math.max(senderLateMs, now - dueMs);
        }
        waitingBytes = Math.max(waitingBytes, voice.connection.waitingBytes);
      }
      const closed = pages.find(({ voice }) => voice.connection.closedBecause);
      if (closed) {
        clearInterval(timer);
        reject(new Error(`a page: ${closed.voice.connection.closedBecause}`));
      } else if (next.every(({ sentAtMs }) => sentAtMs.length >= frames)) {
        clearInterval(timer);
        resolve();
      }
    }, 5);
  });
  return {
    sentAtMs: next.map(({ sentAtMs }) => sentAtMs),
    senderLateMs,
    waitingBytes,
  };
}
