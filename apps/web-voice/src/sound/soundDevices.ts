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
  /** Once ready: a way to the core, which it gets the port of. */
  openCorePort(): MessagePort;
  /** That way is over. Speech that was not played yet is never played. */
  closeCorePort(): void;
  /** Call it at a touch: the browser may want one before it plays. */
  resume(): void;
  /** Whether the browser plays now. It may stop by itself, as in a phone call. */
  isPlaying(): boolean;
  /**
   * Once ready: send this microphone to the core, or none. Throws when the
   * browser cannot join the two.
   */
  hear(
    heard: { microphone: OpenMicrophone; listening: number } | undefined,
  ): void;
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
  /** False on a page without a trusted certificate. */
  mayOpenMicrophone(): boolean;
  /**
   * Whether the browser opens it without asking the person. False when it does
   * not say, as some browsers. It never rejects.
   */
  isMicrophoneAllowed(): Promise<boolean>;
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

const mayOpenMicrophone = () =>
  navigator.mediaDevices?.getUserMedia !== undefined;

export const browserSoundDevices: SoundDevices = {
  mayOpenMicrophone,

  async isMicrophoneAllowed() {
    try {
      const asked = { name: "microphone" as PermissionName };
      return (await navigator.permissions.query(asked)).state === "granted";
    } catch {
      return false;
    }
  },

  async openMicrophone({ onLost, onBack }) {
    if (!mayOpenMicrophone()) throw new MicrophoneError("no_certificate");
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
        console.warn(`web app: the browser gives no microphone: ${error}`);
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
    const tell = (message: ToWorklet, transfer: Transferable[] = []) =>
      node?.port.postMessage(message, transfer);
    const start = async () => {
      if (!context.audioWorklet) throw new Error("no audio worklet");
      await context.audioWorklet.addModule(workletUrl);
    };
    return {
      ready: start(),
      openCorePort() {
        node = new AudioWorkletNode(context, SOUND_NODE, {
          outputChannelCount: [1],
        });
        node.connect(context.destination);
        const { port1: workletEnd, port2: coreEnd } = new MessageChannel();
        tell({ core: workletEnd }, [workletEnd]);
        return coreEnd;
      },
      closeCorePort() {
        // A node of an interrupted browser still holds speech. It would sound
        // when the browser goes on, so the node itself goes.
        node?.disconnect();
        tell({ isOver: true });
        node = undefined;
      },
      // Rejects when the browser does not allow it: `isPlaying` tells that.
      resume: () => void context.resume().catch(() => {}),
      isPlaying: () => context.state === "running",
      hear(heard) {
        source?.disconnect();
        source = undefined;
        tell({ listening: heard?.listening ?? null });
        if (!node || !heard) return;
        source = context.createMediaStreamSource(heard.microphone.stream);
        source.connect(node);
      },
      close() {
        context.onstatechange = null;
        void context.close().catch(() => {});
      },
    };
  },
};
