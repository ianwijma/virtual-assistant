// What a household page does with sound: it sends its microphone in real time,
// and says how much of the speech was heard, as the page's core does
// (crates/bridge/src/playback.rs). No sound is played.
import type { VoiceState, VoiceText } from "../../src/types/protocol";
import type { Connection } from "./connection";
import { FRAME_MS, type Room } from "./room-sound";

const SPEECH_SAMPLES_PER_MS = 24;
const REPORT_EVERY_MS = 100;

export class PageVoice {
  /** When a message of a conversation came, on the clock of `performance.now()`. */
  readonly conversationMessages: number[] = [];
  /** When the device left its rest: it was called. */
  readonly wakes: number[] = [];
  private isInConversation = false;
  private received = 0;
  private heard = 0;
  private isAnswering = false;
  private heardAtMs = 0;
  private readonly timer: ReturnType<typeof setInterval>;

  constructor(readonly connection: Connection) {
    connection.onSpeech = (samples) => {
      if (!this.isAnswering || this.heard >= this.received) {
        this.heardAtMs = performance.now();
      }
      this.isAnswering = true;
      this.received += samples;
    };
    connection.listen(({ type, body }) => {
      if (type === "voice.state") this.onState(body as VoiceState);
      else if (type === "voice.text" && (body as VoiceText).from !== "typed") {
        this.conversationMessages.push(performance.now());
      }
    });
    this.timer = setInterval(() => this.report(), REPORT_EVERY_MS);
  }

  /** It is in no conversation now. */
  get isIdle() {
    return !this.isInConversation && !this.isAnswering;
  }

  private onState({ state }: VoiceState) {
    const now = performance.now();
    if (state !== "idle") {
      this.conversationMessages.push(now);
      if (!this.isInConversation) this.wakes.push(now);
    }
    this.isInConversation = state !== "idle";
    if (state !== "speaking" && this.isAnswering) {
      this.hear();
      this.tellPlayed(true);
      this.isAnswering = false;
      this.received = this.heard;
    }
    if (state !== "speaking" && state !== "listening") {
      this.received = 0;
      this.heard = 0;
    }
  }

  /** Move on in the speech for as long as it was played. */
  private hear() {
    const now = performance.now();
    const played = Math.round((now - this.heardAtMs) * SPEECH_SAMPLES_PER_MS);
    this.heard = Math.min(this.received, this.heard + played);
    this.heardAtMs = now;
  }

  private report() {
    if (!this.isAnswering || this.heard >= this.received) return;
    this.hear();
    this.tellPlayed(false);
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

/**
 * Every page hears its room for this long, in real time. Gives when it began, and
 * by how much the latest frame was late: this program has to keep up too.
 */
export async function hear(
  pages: { voice: PageVoice; room: Room }[],
  seconds: number,
) {
  const frames = Math.round((seconds * 1000) / FRAME_MS);
  const startedAtMs = performance.now();
  let latestMs = 0;
  // The frames of the pages do not come at the same moment.
  const next = pages.map((page, index) => ({
    ...page,
    shiftMs: (index * FRAME_MS) / pages.length,
    index: 0,
  }));
  await new Promise<void>((resolve, reject) => {
    const timer = setInterval(() => {
      const now = performance.now();
      for (const page of next) {
        for (; page.index < frames; page.index++) {
          // A frame can be sent once its 20 ms are over.
          const dueMs =
            startedAtMs + page.shiftMs + (page.index + 1) * FRAME_MS;
          if (dueMs > now) break;
          latestMs = Math.max(latestMs, now - dueMs);
          page.voice.connection.sendSound(page.room.frame(page.index));
        }
      }
      const closed = pages.find(({ voice }) => voice.connection.closedBecause);
      if (closed) {
        clearInterval(timer);
        reject(new Error(`a page: ${closed.voice.connection.closedBecause}`));
      } else if (next.every(({ index }) => index >= frames)) {
        clearInterval(timer);
        resolve();
      }
    }, 5);
  });
  return { startedAtMs, latestMs };
}
