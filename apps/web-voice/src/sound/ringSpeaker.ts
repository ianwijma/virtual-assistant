// The audio context that rings: the alarm, over and over. It is not the one of
// `soundDevices.ts`, which is there only in a call and for the wake word.
import { sounds } from "@heem/assets/sounds";

export interface RingSpeaker {
  /**
   * Fetches the alarm and makes it ready to play, once. Rejects when it is not
   * there: call it again later.
   */
  load(): Promise<void>;
  isRunning(): boolean;
  /** The browser took the sound away, as in a phone call. */
  isInterrupted(): boolean;
  /** Its clock, in seconds. It moves only while the browser really plays. */
  time(): number;
  /** Call it at a touch: the browser may want one before it plays. */
  resume(): void;
  /** Nothing runs and nothing is heard, until the next `resume`. */
  pause(): void;
  /** Once loaded: the alarm sounds for as long as the browser plays. */
  startAlarm(): void;
  stopAlarm(): void;
  close(): void;
}

/** Kept for as long as the page lives: a speaker can be made anew without home. */
let alarm: AudioBuffer | undefined;
let loading: Promise<void> | undefined;

async function fetchAlarm() {
  const response = await fetch(sounds.alarm);
  if (!response.ok) throw new Error(`the alarm: ${response.status}`);
  // One that plays nothing, so it needs no touch and no speaker can close it.
  const decoder = new OfflineAudioContext(1, 1, 48_000);
  alarm = await decoder.decodeAudioData(await response.arrayBuffer());
}

function loadAlarm() {
  loading ??= fetchAlarm().catch((error: unknown) => {
    loading = undefined;
    throw error;
  });
  return loading;
}

/** Throws when this browser has no sound. */
export function openRingSpeaker(onChange: () => void): RingSpeaker {
  const context = new AudioContext();
  context.onstatechange = onChange;
  let source: AudioBufferSourceNode | undefined;
  const stopAlarm = () => {
    source?.stop();
    source?.disconnect();
    source = undefined;
  };
  return {
    load: loadAlarm,
    isRunning: () => context.state === "running",
    // TypeScript may not know this state, which Safari has.
    isInterrupted: () => (context.state as string) === "interrupted",
    time: () => context.currentTime,
    // Both reject when the browser does not allow it: the clock tells that.
    resume: () => void context.resume().catch(() => {}),
    pause: () => void context.suspend().catch(() => {}),
    startAlarm() {
      if (!alarm) return;
      stopAlarm();
      source = new AudioBufferSourceNode(context, {
        buffer: alarm,
        loop: true,
      });
      source.connect(context.destination);
      source.start();
    },
    stopAlarm,
    close() {
      context.onstatechange = null;
      stopAlarm();
      void context.close().catch(() => {});
    },
  };
}
