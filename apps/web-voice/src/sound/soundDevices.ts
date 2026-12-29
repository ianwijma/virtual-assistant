// The microphone and the speaker of a browser.
import { SOUND_NODE, type ToWorklet } from "./soundNode";
import workletUrl from "./soundWorklet?worker&url";

/** Why the browser gives no microphone. */
export type MicrophoneFailure =
  | "refused"
  | "no_microphone"
  /** Another app has it, or the browser cannot open it now. */
  | "taken"
  /** The browser gives none on a page without a trusted certificate. */
  | "no_certificate";

export class MicrophoneError extends Error {
  constructor(readonly failure: MicrophoneFailure) {
    super(`the microphone cannot be used: ${failure}`);
    this.name = "MicrophoneError";
  }
}

export interface OpenMicrophone {
  stream: MediaStream;
  /** Let go of it, so that the browser's sign for it goes away. */
  close(): void;
}

/** The speaker, and the way of the microphone to the core. */
export interface SoundOutput {
  /** Rejects when this browser cannot play. */
  ready: Promise<void>;
  /** Once ready: a new port for the core, in place of the one before. */
  openCorePort(): MessagePort;
  /** Call it at a touch: the browser may want one before it plays. */
  resume(): void;
  /** Whether the browser plays now. It may stop by itself, as in a phone call. */
  isPlaying(): boolean;
  hear(microphone: OpenMicrophone | undefined): void;
  close(): void;
}

export interface SoundDevices {
  /**
   * Rejects with a `MicrophoneError`. `onLost` is called when it is gone or
   * silent by itself, and `onBack` when it is heard again after that.
   */
  openMicrophone(events: {
    onLost: () => void;
    onBack: () => void;
  }): Promise<OpenMicrophone>;
  openOutput(onChange: () => void): SoundOutput;
}

function failureOf(error: unknown): MicrophoneFailure {
  const name = error instanceof DOMException ? error.name : "";
  if (name === "NotAllowedError") return "refused";
  if (name === "NotFoundError") return "no_microphone";
  return "taken";
}

/** How long a microphone may be silent by itself before it counts as lost. */
const SILENT_MS = 1000;

export const browserSoundDevices: SoundDevices = {
  async openMicrophone({ onLost, onBack }) {
    if (!navigator.mediaDevices?.getUserMedia) {
      throw new MicrophoneError("no_certificate");
    }
    const stream = await navigator.mediaDevices
      .getUserMedia({
        audio: {
          channelCount: 1,
          echoCancellation: true,
          noiseSuppression: true,
          autoGainControl: true,
        },
      })
      .catch((error: unknown) => {
        throw new MicrophoneError(failureOf(error));
      });
    let isLost = false;
    let silence: ReturnType<typeof setTimeout> | undefined;
    const lose = () => {
      isLost = true;
      onLost();
    };
    for (const track of stream.getTracks()) {
      // Not called for our own `stop`.
      track.onended = lose;
      track.onmute = () => {
        clearTimeout(silence);
        silence = setTimeout(lose, SILENT_MS);
      };
      // Silent from the start: no event tells that.
      if (track.muted) silence = setTimeout(lose, SILENT_MS);
      track.onunmute = () => {
        clearTimeout(silence);
        if (isLost) onBack();
        isLost = false;
      };
    }
    return {
      stream,
      close() {
        clearTimeout(silence);
        for (const track of stream.getTracks()) {
          track.onended = null;
          track.onmute = null;
          track.onunmute = null;
          track.stop();
        }
      },
    };
  },

  openOutput(onChange) {
    const context = new AudioContext({ latencyHint: "interactive" });
    context.onstatechange = onChange;
    let node: AudioWorkletNode | undefined;
    let source: MediaStreamAudioSourceNode | undefined;
    let microphone: OpenMicrophone | undefined;
    const tell = (message: ToWorklet, transfer: Transferable[] = []) =>
      node?.port.postMessage(message, transfer);

    const connect = () => {
      source?.disconnect();
      source = undefined;
      tell({ isHeard: microphone !== undefined });
      if (!node || !microphone) return;
      source = context.createMediaStreamSource(microphone.stream);
      source.connect(node);
    };
    const start = async () => {
      if (!context.audioWorklet) throw new Error("no audio worklet");
      await context.audioWorklet.addModule(workletUrl);
      node = new AudioWorkletNode(context, SOUND_NODE, {
        outputChannelCount: [1],
      });
      node.connect(context.destination);
      connect();
    };
    return {
      ready: start(),
      openCorePort() {
        const { port1: workletEnd, port2: coreEnd } = new MessageChannel();
        tell({ core: workletEnd }, [workletEnd]);
        return coreEnd;
      },
      // Rejects when the browser does not allow it: `isPlaying` tells that.
      resume: () => void context.resume().catch(() => {}),
      isPlaying: () => context.state === "running",
      hear(next) {
        if (next === microphone) return;
        microphone = next;
        connect();
      },
      close() {
        context.onstatechange = null;
        void context.close().catch(() => {});
      },
    };
  },
};
