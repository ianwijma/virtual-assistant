// The sound between the page and the core of the web app. It goes over a port of
// its own, from the audio worklet straight to the core's worker, so a busy page
// does not hold it up.
import type { AudioFrame } from "./types/protocol";

/** What the core sends to the speaker. */
export type ToSpeaker =
  /** 20 ms of speech: mono 16-bit at 24 kHz, little-endian. */
  | Uint8Array<ArrayBuffer>
  /** Drop what is left, and count from zero in the round of this number. */
  | number;

/** What the audio worklet sends to the core. */
export type FromSoundPort =
  /** 20 ms of the microphone: mono 16-bit at 16 kHz, little-endian. */
  | ArrayBuffer
  /** The frames after this one belong to this time of listening. */
  | { listening: number }
  /** How many samples of speech were played in this round. */
  | { round: number; heardSamples: number };

/** What the page listens for: a call, or outside a call too, the wake word. */
export type ListensFor = "call" | "wake_word";

/** One take of a recording of the person's voice. */
export type TakeKind = "sentence" | "wake_word";

/** What the core tells of a recording: the sound level now, or a take that ended. */
export type Recorded = {
  /** The time of listening of the recording. */
  recordingNumber: number;
} & (
  | { levelDbfs: number }
  | {
      take: { frames: AudioFrame[]; veryQuiet: boolean; cutAtLimit: boolean };
    }
);

/**
 * What the page asks of the worker, beside the messages of the bridge.
 * `soundPort` is the other end of the worklet's port, or null when there is no
 * speaker any more. `listening` is the time of listening whose frames count, or
 * null for none. `take` is one take of a recording, whose frames are those of
 * its time of listening, or null when the recording is over.
 */
type SoundRequest =
  | { soundPort: MessagePort | null }
  | { listening: number | null; listensFor: ListensFor }
  | { take: { listening: number; kind: TakeKind } | null }
  | { microphoneQuiet: true };

/** The page's way to the sound of its core. */
export interface CoreSound {
  /** Join the core with an audio worklet, in place of the one before. */
  join(port: MessagePort): void;
  leave(): void;
  /**
   * Only the frames of this time of listening go out, which the worklet names
   * with the same number. Without one none do, also none that are still on their
   * way: frames and messages take different ways, so a late frame would come
   * after the mute or the end of the call. For a call, the default, they go out
   * only while that call is on.
   */
  listen(listening: number | undefined, listensFor?: ListensFor): void;
  /**
   * Send silence, so that the server ends the turn. Call it before the
   * `call.mute` that goes with it.
   */
  microphoneQuiet(): void;
  /**
   * Record one take, in place of `listen`: no frame goes out until
   * `endRecording`. The takes of one recording have the same number, and a
   * recording never has that of another time of listening.
   */
  startTake(listening: number, kind: TakeKind): void;
  /** Drops a take that runs. */
  endRecording(): void;
  /** Gives a function that stops it. */
  onRecorded(listener: (recorded: Recorded) => void): () => void;
}

export function coreSoundOf(worker: Worker): CoreSound {
  const ask = (request: SoundRequest, transfer: Transferable[] = []) =>
    worker.postMessage(request, transfer);
  return {
    join: (port) => ask({ soundPort: port }, [port]),
    leave: () => ask({ soundPort: null }),
    listen: (listening, listensFor = "call") =>
      ask({ listening: listening ?? null, listensFor }),
    microphoneQuiet: () => ask({ microphoneQuiet: true }),
    startTake: (listening, kind) => ask({ take: { listening, kind } }),
    endRecording: () => ask({ take: null }),
    onRecorded(listener) {
      const hear = ({
        data,
      }: MessageEvent<{ recorded?: Recorded } | string>) => {
        if (typeof data === "object" && data?.recorded) listener(data.recorded);
      };
      worker.addEventListener("message", hear);
      return () => worker.removeEventListener("message", hear);
    },
  };
}

/** The core, as far as its sound goes. */
export interface SoundingCore {
  setSpeaker(speaker: ((what: ToSpeaker) => void) | undefined): void;
  speechHeard(round: number, samples: number): void;
  /** For the connection of now: a frame goes out on no later one. */
  setListening(isListening: boolean, isForWakeWord: boolean): void;
  microphoneFrame(bytes: Uint8Array): void;
  microphoneQuiet(): void;
  /** Until `endRecording` a frame goes to the recording, and never out. */
  startTake(recordingNumber: number, isWakeWord: boolean): void;
  endRecording(): void;
}

/** In the worker: does what the page asks. Any other message is passed over. */
export function soundRequests(core: SoundingCore) {
  let joined: MessagePort | undefined;
  /** The time of listening the page allows. */
  let allowed: number | null = null;
  return (request: object) => {
    if ("listening" in request) {
      const { listening, listensFor } = request as Extract<
        SoundRequest,
        { listensFor: ListensFor }
      >;
      allowed = listening;
      core.setListening(listening !== null, listensFor === "wake_word");
    }
    if ("take" in request) {
      const take = request.take as { listening: number; kind: TakeKind } | null;
      allowed = take?.listening ?? null;
      if (take) core.startTake(take.listening, take.kind === "wake_word");
      else core.endRecording();
    }
    if ("microphoneQuiet" in request) core.microphoneQuiet();
    if (!("soundPort" in request)) return;
    joined?.close();
    const port = (request.soundPort as MessagePort | null) ?? undefined;
    joined = port;
    if (!port) {
      core.setSpeaker(undefined);
      return;
    }
    /** The time of listening the frames of this port belong to. */
    let current: number | undefined;
    port.onmessage = ({ data }: MessageEvent<FromSoundPort>) => {
      if (data instanceof ArrayBuffer) {
        if (current === allowed) core.microphoneFrame(new Uint8Array(data));
      } else if ("listening" in data) current = data.listening;
      else core.speechHeard(data.round, data.heardSamples);
    };
    core.setSpeaker((what) => port.postMessage(what));
  };
}
