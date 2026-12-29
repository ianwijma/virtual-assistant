// The sound between the page and the core of the web app. It goes over a port of
// its own, from the audio worklet straight to the core's worker, so a busy page
// does not hold it up.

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
  /** How many samples of speech were played in this round. */
  | { round: number; heardSamples: number };

/**
 * What the page asks of the worker, beside the messages of the bridge.
 * `soundPort` is the other end of the worklet's port, or null when there is no
 * speaker any more.
 */
type SoundRequest =
  | { soundPort: MessagePort | null }
  | { microphoneQuiet: true };

/** The page's way to the sound of its core. */
export interface CoreSound {
  /** Join the core with an audio worklet, in place of the one before. */
  join(port: MessagePort): void;
  leave(): void;
  /**
   * The microphone is not heard from now on, so that the server ends the turn.
   * Call it before the `call.mute` that goes with it.
   */
  microphoneQuiet(): void;
}

export function coreSoundOf(worker: Worker): CoreSound {
  const ask = (request: SoundRequest, transfer: Transferable[] = []) =>
    worker.postMessage(request, transfer);
  return {
    join: (port) => ask({ soundPort: port }, [port]),
    leave: () => ask({ soundPort: null }),
    microphoneQuiet: () => ask({ microphoneQuiet: true }),
  };
}

/** The core, as far as its sound goes. */
export interface SoundingCore {
  setSpeaker(speaker: ((what: ToSpeaker) => void) | undefined): void;
  speechHeard(round: number, samples: number): void;
  microphoneFrame(bytes: Uint8Array): void;
  microphoneQuiet(): void;
}

/** In the worker: does what the page asks. Any other message is passed over. */
export function soundRequests(core: SoundingCore) {
  let joined: MessagePort | undefined;
  return (request: object) => {
    if ("microphoneQuiet" in request) core.microphoneQuiet();
    if (!("soundPort" in request)) return;
    joined?.close();
    const port = (request.soundPort as MessagePort | null) ?? undefined;
    joined = port;
    if (!port) {
      core.setSpeaker(undefined);
      return;
    }
    port.onmessage = ({ data }: MessageEvent<FromSoundPort>) => {
      if (data instanceof ArrayBuffer) {
        core.microphoneFrame(new Uint8Array(data));
      } else core.speechHeard(data.round, data.heardSamples);
    };
    core.setSpeaker((what) => port.postMessage(what));
  };
}
