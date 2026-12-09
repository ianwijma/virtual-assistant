import type { TagEvent, VoiceState } from "@heem/bridge";

/** One thing the server did, at a time on the page clock. */
export interface RecordedEvent {
  at_seconds: number;
  voice_state?: VoiceState;
  tag_event?: TagEvent;
  /** The answer's speech starts playing now. */
  speech_start?: true;
}

/** A stream of voice state, tag events and speech, recorded for the test page. */
export interface Recording {
  speech_url: string;
  /** The sample rate of the stream, which `clause_start_sample` counts in. */
  speech_sample_rate: number;
  /** Where the run ends and loops. Default: one second after the last event. */
  end_seconds?: number;
  events: RecordedEvent[];
}

/** What the player drives. `DrivePlayer` fits it. */
export interface StreamTarget {
  setVoiceState(voiceState: VoiceState): void;
  addTagEvent(tagEvent: TagEvent): void;
  /**
   * Start the speech; resolves when playback has started. `streamSampleRate`
   * is the rate tag moments count in.
   */
  speak(url: string, streamSampleRate: number): Promise<void>;
}

export interface RecordedStreamPlayer {
  /** Start from the beginning; also restarts a run that is going. */
  start(): void;
  stop(): void;
  /** Seconds since the run started; 0 when stopped. */
  elapsedSeconds(): number;
  readonly durationSeconds: number;
}

const TICK_MS = 10;
const SECONDS_AFTER_LAST_EVENT = 1;

export async function loadRecording(url: string): Promise<Recording> {
  const response = await fetch(url);
  if (!response.ok)
    throw new Error(`recording ${url}: HTTP ${response.status}`);
  return (await response.json()) as Recording;
}

/**
 * Play a recording on the page clock. Events fire in order as their time
 * passes. With `loop` the run starts again at the end.
 */
export function createRecordedStreamPlayer(
  recording: Recording,
  target: StreamTarget,
  loop = true,
): RecordedStreamPlayer {
  const events = [...recording.events].sort(
    (a, b) => a.at_seconds - b.at_seconds,
  );
  const last = events.length ? events[events.length - 1].at_seconds : 0;
  const durationSeconds =
    recording.end_seconds ?? last + SECONDS_AFTER_LAST_EVENT;

  let timer: ReturnType<typeof setInterval> | null = null;
  let startMs = 0;
  let next = 0;

  const fire = (event: RecordedEvent) => {
    if (event.voice_state) target.setVoiceState(event.voice_state);
    if (event.tag_event) target.addTagEvent(event.tag_event);
    if (event.speech_start) {
      target
        .speak(recording.speech_url, recording.speech_sample_rate)
        .catch((error) => {
          console.error("recorded stream: speech failed", error);
        });
    }
  };

  const tick = () => {
    const seconds = (performance.now() - startMs) / 1000;
    while (next < events.length && events[next].at_seconds <= seconds) {
      fire(events[next++]);
    }
    if (seconds >= durationSeconds) {
      if (loop) restart();
      else stop();
    }
  };

  const restart = () => {
    startMs = performance.now();
    next = 0;
    tick();
  };

  const stop = () => {
    if (timer !== null) clearInterval(timer);
    timer = null;
  };

  return {
    durationSeconds,
    start() {
      stop();
      timer = setInterval(tick, TICK_MS);
      restart();
    },
    stop,
    elapsedSeconds: () =>
      timer === null ? 0 : (performance.now() - startMs) / 1000,
  };
}
