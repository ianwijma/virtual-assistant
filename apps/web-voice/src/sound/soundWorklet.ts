// Runs in the browser's audio thread, as one node: the microphone is its input
// and the speaker its output. Its frames go straight to the core's worker.
import type { FromSoundPort, ToSpeaker } from "@heem/bridge/core-sound";
import { MicrophoneFrames, SpeechQueue } from "./soundFrames";
import { SOUND_NODE, type ToWorklet } from "./soundNode";

// Only what is used here of the worklet's own globals.
declare const sampleRate: number;
declare const registerProcessor: (name: string, processor: unknown) => void;
declare class AudioWorkletProcessor {
  readonly port: MessagePort;
}

/** How often the core hears how much was played: every 20 ms. */
const REPORT_SAMPLES = sampleRate / 50;

class SoundProcessor extends AudioWorkletProcessor {
  private core: MessagePort | undefined;
  private microphone: MicrophoneFrames | undefined;
  private readonly speech = new SpeechQueue(sampleRate);
  private round = 0;
  private sinceReport = 0;
  private isOver = false;

  constructor() {
    super();
    this.port.onmessage = ({ data }: MessageEvent<ToWorklet>) => {
      if ("core" in data) this.join(data.core);
      else if ("listening" in data) this.listen(data.listening);
      else this.isOver = true;
    };
  }

  private listen(listening: number | null) {
    this.microphone = undefined;
    if (listening === null) return;
    this.core?.postMessage({ listening } satisfies FromSoundPort);
    // A new one each time: nothing of before a mute goes out after it.
    this.microphone = new MicrophoneFrames(sampleRate, (frame) =>
      this.core?.postMessage(frame satisfies FromSoundPort, [frame]),
    );
  }

  private join(core: MessagePort) {
    this.core = core;
    core.onmessage = ({ data }: MessageEvent<ToSpeaker>) => {
      if (typeof data === "number") {
        this.speech.clear();
        this.round = data;
      } else this.speech.add(data);
    };
  }

  process(inputs: Float32Array[][], outputs: Float32Array[][]) {
    // No channel while no microphone is connected.
    const heard = inputs[0]?.[0];
    if (heard) this.microphone?.push(heard);

    const [first, ...others] = outputs[0] ?? [];
    if (first && !this.speech.isEmpty) {
      this.speech.play(first);
      for (const other of others) other.set(first);
      this.sinceReport += first.length;
      if (this.speech.isEmpty || this.sinceReport >= REPORT_SAMPLES) {
        this.sinceReport = 0;
        this.core?.postMessage({
          round: this.round,
          heardSamples: this.speech.heardSamples,
        } satisfies FromSoundPort);
      }
    }
    // False lets the browser clear it away.
    return !this.isOver;
  }
}

registerProcessor(SOUND_NODE, SoundProcessor);
