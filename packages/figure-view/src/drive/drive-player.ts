import type { Pose, TagEvent, VoiceState } from "@heem/bridge";
import init, { DriveHandle } from "#heem-figure-wasm";
import { FigureView, type FigureViewOptions } from "../figure-view";
import type { FigureReference } from "./fake-character-store";
import { HeardSpeechClock } from "./heard-clock";

/** The figure is drawn at most this often. */
const MAX_FRAMES_PER_SECOND = 30;
const MAX_FRAME_SECONDS = 0.1;

/** What the driver reports; the same fields as `DriveStatus` in the core. */
export interface DriveStatus {
  figure_state: string;
  expression: string | null;
  gesture: string | null;
  queued_tags: number;
  dropped_tags: string[];
}

export interface DrivePlayer {
  readonly view: FigureView;
  readonly stateNames: string[];
  setVoiceState(voiceState: VoiceState): void;
  addTagEvent(tagEvent: TagEvent): void;
  /**
   * How many characters of the reply text the page has shown. The tags at a
   * text offset fire when the count reaches their offset.
   */
  setShownTextChars(shownChars: number): void;
  /**
   * Play a sound the mouth follows. Resolves when playback has started.
   * `streamSampleRate` is the rate of the stream, which tag moments count
   * in; the browser may decode the sound at another rate.
   */
  speak(url: string, streamSampleRate: number): Promise<void>;
  /**
   * Cut the speech short, as when the person says "stop". The tags not yet
   * played are dropped, those for after the answer among them.
   */
  stopSpeech(): void;
  /**
   * Where the device's own playback of the answer is: `samplesHeard` samples
   * at `sampleRateHz`, counted from the start of the answer. The tags fire by
   * this audio clock when the page does not play the sound itself.
   */
  reportSpeechHeard(samplesHeard: number, sampleRateHz: number): void;
  /**
   * The device's playback stopped, or the reply ended. The tags then no longer
   * fire by the device's playback position.
   */
  clearSpeechHeard(): void;
  /** Stops the figure's time, for reduced motion: it stands as it is, and is still drawn. */
  setStill(still: boolean): void;
  status(): DriveStatus;
  dispose(): void;
}

/** Mix every channel of a decoded sound into one. */
function mixToMono(buffer: AudioBuffer): Float32Array<ArrayBuffer> {
  const mono = new Float32Array(buffer.length);
  for (let channel = 0; channel < buffer.numberOfChannels; channel++) {
    const samples = buffer.getChannelData(channel);
    for (let i = 0; i < samples.length; i++) mono[i] += samples[i];
  }
  if (buffer.numberOfChannels > 1) {
    for (let i = 0; i < mono.length; i++) mono[i] /= buffer.numberOfChannels;
  }
  return mono;
}

/**
 * Load the core and a figure package, and run the frame loop with the
 * driver: voice state, tag events and speech go in, the pose goes to the view.
 */
export async function createDrivePlayer(
  canvas: HTMLCanvasElement,
  packageUrl: string,
  figure: FigureReference | null,
  options?: FigureViewOptions,
  /** Called once, after the first frame was drawn without an error. */
  onFrameDrawn?: () => void,
): Promise<DrivePlayer> {
  await init();
  const response = await fetch(packageUrl);
  if (!response.ok) {
    throw new Error(`figure package ${packageUrl}: HTTP ${response.status}`);
  }
  const packageBytes = new Uint8Array(await response.arrayBuffer());
  const seed = Math.floor(Math.random() * 2 ** 32);
  // Without a character record (the device holds only the package), the first
  // choice of every option shows.
  const handle = figure
    ? DriveHandle.forCharacter(packageBytes, JSON.stringify(figure), seed)
    : new DriveHandle(packageBytes, seed);
  const view = new FigureView(canvas, options);
  await view.load(handle.modelBytes());
  view.hideParts(handle.hiddenParts());

  let audioContext: AudioContext | null = null;
  let source: AudioBufferSourceNode | null = null;
  let speechStart = 0;
  let speaking = false;
  let stopped = false;
  let disposed = false;
  let still = false;
  let frameRequest = 0;
  let lastFrameMs = -1;
  let latestSpeech = 0;
  let reportFrameDrawn = onFrameDrawn;

  /** Seconds between the audio graph and the speakers. */
  const latencySeconds = (context: AudioContext): number =>
    (context.baseLatency || 0) + (context.outputLatency || 0);

  // The device's own playback of the answer, when the page does not play it.
  const heardClock = new HeardSpeechClock();

  const audioPosition = (): number => {
    if (!speaking || !audioContext) {
      return heardClock.positionSeconds(performance.now()) ?? -1;
    }
    return (
      audioContext.currentTime - speechStart - latencySeconds(audioContext)
    );
  };

  const frame = (nowMs: number) => {
    if (stopped) return;
    frameRequest = requestAnimationFrame(frame);
    if (document.hidden) {
      lastFrameMs = -1;
      return;
    }
    if (
      lastFrameMs >= 0 &&
      nowMs - lastFrameMs < 1000 / MAX_FRAMES_PER_SECOND - 2
    ) {
      return;
    }
    const dt =
      lastFrameMs < 0 || still
        ? 0
        : Math.min(MAX_FRAME_SECONDS, (nowMs - lastFrameMs) / 1000);
    lastFrameMs = nowMs;
    const pose: Pose = JSON.parse(handle.step(dt, audioPosition()));
    view.applyPose(pose);
    view.update(dt);
    // Reached only when the pose, the update and the draw all went through.
    if (reportFrameDrawn) {
      const report = reportFrameDrawn;
      reportFrameDrawn = undefined;
      report();
    }
  };
  frameRequest = requestAnimationFrame(frame);

  const onResize = () => view.resize();
  window.addEventListener("resize", onResize);

  const endSpeech = () => {
    if (disposed) return;
    speaking = false;
    source = null;
    handle.clearSpeech();
  };

  return {
    view,
    stateNames: handle.stateNames(),
    setVoiceState: (voiceState) => {
      if (!disposed) handle.setVoiceState(JSON.stringify(voiceState));
    },
    addTagEvent: (tagEvent) => {
      if (!disposed) handle.addTagEvent(JSON.stringify(tagEvent));
    },
    setShownTextChars: (shownChars) => {
      if (!disposed) handle.setShownTextChars(shownChars);
    },
    reportSpeechHeard: (samplesHeard, sampleRateHz) => {
      if (disposed) return;
      handle.setTagSampleRate(sampleRateHz);
      handle.setConfirmedHeardSeconds(samplesHeard / sampleRateHz);
      heardClock.report(samplesHeard, sampleRateHz, performance.now());
    },
    clearSpeechHeard: () => {
      if (disposed) return;
      heardClock.clear();
      if (!speaking) handle.clearSpeech();
    },
    setStill: (on) => {
      still = on;
    },
    status: () => JSON.parse(handle.status()) as DriveStatus,
    async speak(url, streamSampleRate) {
      if (disposed) return;
      const request = ++latestSpeech;
      const outdated = () => disposed || request !== latestSpeech;
      audioContext ??= new AudioContext();
      const context = audioContext;
      await context.resume();
      if (outdated()) return;
      const encoded = await (await fetch(url)).arrayBuffer();
      if (outdated()) return;
      const decoded = await context.decodeAudioData(encoded);
      if (outdated()) return;
      source?.stop();
      handle.setSpeech(mixToMono(decoded), decoded.sampleRate);
      // The decoded samples are at the context's rate; tag moments are not.
      handle.setTagSampleRate(streamSampleRate);
      const node = context.createBufferSource();
      node.buffer = decoded;
      node.connect(context.destination);
      node.onended = () => {
        if (source !== node) return;
        // The sound reaches the speakers outputLatency after the source ends.
        const latencyMs = latencySeconds(context) * 1000;
        setTimeout(() => {
          if (source === node) endSpeech();
        }, latencyMs);
      };
      source = node;
      speechStart = context.currentTime;
      speaking = true;
      node.start();
    },
    stopSpeech() {
      if (disposed) return;
      latestSpeech++;
      if (source) {
        source.onended = null;
        source.stop();
        endSpeech();
      }
      handle.speechPlaybackStopped();
    },
    dispose() {
      if (disposed) return;
      disposed = true;
      stopped = true;
      cancelAnimationFrame(frameRequest);
      window.removeEventListener("resize", onResize);
      if (source) source.onended = null;
      source?.stop();
      source = null;
      void audioContext?.close();
      view.dispose();
      handle.free();
    },
  };
}
