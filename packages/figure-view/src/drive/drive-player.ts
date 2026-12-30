import type { Pose, TagEvent, VoiceState } from "@heem/bridge";
import init, { DriveHandle } from "#heem-figure-wasm";
import { FigureView, type FigureViewOptions } from "../figure-view";
import type { FigureReference } from "./fake-character-store";
import { HeardSpeechClock, VOICE_SAMPLE_RATE_HZ } from "./heard-clock";
import { HeardLoudness } from "./heard-loudness";

/** The figure is drawn at most this often. */
const MAX_FRAMES_PER_SECOND = 30;
const MAX_FRAME_SECONDS = 0.1;
/** A sleeping figure only breathes: 5 frames a second (rendering.md). */
const ASLEEP_FRAME_MS = 200;
const MAX_ASLEEP_FRAME_SECONDS = 0.3;

/**
 * How the figure rests on the idle screen: `asleep` holds the asleep pose,
 * `hidden` stops its time and its drawing, for a screen on which it cannot be
 * seen.
 */
export type FigureRest = "awake" | "asleep" | "hidden";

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
   * How loud the speech is that the device plays, in values of 20 ms from
   * `fromSample` of the answer on (`voice.speech_loudness`). The mouth follows
   * it at the position of `reportSpeechHeard`.
   */
  reportSpeechLoudness(fromSample: number, loudness: readonly number[]): void;
  /**
   * The reply ended. The tags then no longer fire by the device's playback
   * position, and the mouth closes.
   */
  clearSpeechHeard(): void;
  /**
   * The device's playback stopped, `samplesHeard` samples into the answer. The
   * same as `clearSpeechHeard`. When there was more to hear, the answer was cut
   * short: the tags not yet played are dropped, and a figure that flies lands.
   */
  reportPlaybackStopped(samplesHeard: number): void;
  /**
   * Show other choices, such as a colour, on the figure as it stands: what it
   * does goes on. Of several calls the last one wins.
   */
  setChoices(choices: Record<string, string>): Promise<void>;
  /**
   * Lets the figure sleep, or stops drawing it, until it is set to `awake`.
   * A sleeping figure wakes by itself while the device does something, such as
   * ringing. One without an asleep pose stays as it is.
   */
  setRest(rest: FigureRest): void;
  /**
   * A card appeared on the screen: the figure looks at it for a moment and
   * back again. `right` and `up` say where it is from the figure, as the person
   * sees the screen: 1 is a whole screen away.
   */
  lookAtCard(right: number, up: number): void;
  /** Stops the figure's time, for reduced motion: it stands as it is, and is still drawn. */
  setStill(still: boolean): void;
  /**
   * Call this after each frame, with how long the page worked on it: the pose,
   * the springs and the draw calls. What the graphics card then does is not in it.
   */
  watchFrames(onFrame: ((workMs: number) => void) | null): void;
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

async function readPackage(packageUrl: string): Promise<Uint8Array> {
  const response = await fetch(packageUrl);
  if (!response.ok) {
    throw new Error(`figure package ${packageUrl}: HTTP ${response.status}`);
  }
  return new Uint8Array(await response.arrayBuffer());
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
  const seed = Math.floor(Math.random() * 2 ** 32);
  // Without a character record (the device holds only the package), the first
  // choice of every option shows.
  const packageBytes = await readPackage(packageUrl);
  const handle = figure
    ? DriveHandle.forCharacter(packageBytes, JSON.stringify(figure), seed)
    : new DriveHandle(packageBytes, seed);
  /** Put the look of the choices the core holds on the figure. */
  const showLook = (on: FigureView) =>
    on.setLook(
      handle.hiddenParts(),
      new Map(
        handle
          .texturedMaterials()
          .map((material) => [material, handle.textureBytes(material)]),
      ),
    );
  let made: FigureView | undefined;
  try {
    made = new FigureView(canvas, options);
    await made.load(handle.modelBytes());
    await showLook(made);
  } catch (error) {
    made?.dispose();
    handle.free();
    throw error;
  }
  const view = made;

  let audioContext: AudioContext | null = null;
  let source: AudioBufferSourceNode | null = null;
  let speechStart = 0;
  let speaking = false;
  let stopped = false;
  let disposed = false;
  let still = false;
  let rest: FigureRest = "awake";
  let sleepsSoundly = false;
  let frameRequest = 0;
  let frameTimer: ReturnType<typeof setTimeout> | undefined;
  let lastFrameMs = -1;
  /** The time of the last step, also across a hidden page and a rest. */
  let lastStepMs = -1;
  let latestChoices = 0;
  let latestSpeech = 0;
  let reportFrameDrawn = onFrameDrawn;
  let reportFrameWork: ((workMs: number) => void) | null = null;

  /** Seconds between the audio graph and the speakers. */
  const latencySeconds = (context: AudioContext): number =>
    (context.baseLatency || 0) + (context.outputLatency || 0);

  // The device's own playback of the answer, when the page does not play it.
  const heardClock = new HeardSpeechClock();
  const heardLoudness = new HeardLoudness();

  /** The loudness heard now, 0 when the device plays nothing at this moment. */
  const loudnessNow = (position: number): number =>
    !speaking && heardClock.isRunning(performance.now())
      ? heardLoudness.at(position, VOICE_SAMPLE_RATE_HZ)
      : 0;

  const audioPosition = (): number => {
    if (!speaking || !audioContext) {
      return heardClock.positionSeconds(performance.now()) ?? -1;
    }
    return (
      audioContext.currentTime - speechStart - latencySeconds(audioContext)
    );
  };

  const requestFrame = () => {
    if (!sleepsSoundly) {
      frameRequest = requestAnimationFrame(frame);
      return;
    }
    // A timer, so that the browser does not work for every screen refresh
    // through the night.
    frameTimer = setTimeout(() => {
      frameRequest = requestAnimationFrame(frame);
    }, ASLEEP_FRAME_MS);
  };
  const stopFrames = () => {
    cancelAnimationFrame(frameRequest);
    clearTimeout(frameTimer);
  };
  /** Draw at the full rate again, carrying on from where the figure is. */
  const restartFrames = () => {
    stopFrames();
    sleepsSoundly = false;
    lastFrameMs = -1;
    if (!stopped && rest !== "hidden") requestFrame();
  };

  const frame = (nowMs: number) => {
    if (stopped) return;
    requestFrame();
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
    const workStartedMs = reportFrameWork ? performance.now() : 0;
    const dt =
      lastFrameMs < 0 || still
        ? 0
        : Math.min(
            sleepsSoundly ? MAX_ASLEEP_FRAME_SECONDS : MAX_FRAME_SECONDS,
            (nowMs - lastFrameMs) / 1000,
          );
    lastFrameMs = nowMs;
    // The poses and the springs skip what was cut off above. A flight follows
    // the real time, so that it ends in time.
    const missed = lastStepMs < 0 ? 0 : (nowMs - lastStepMs) / 1000 - dt;
    lastStepMs = nowMs;
    if (missed > 0) handle.passMissedTime(missed);
    const position = audioPosition();
    handle.setHeardLoudness(loudnessNow(position));
    const pose: Pose = JSON.parse(handle.step(dt, position));
    view.applyPose(pose);
    view.update(dt);
    sleepsSoundly = handle.sleepsSoundly();
    reportFrameWork?.(performance.now() - workStartedMs);
    // Reached only when the pose, the update and the draw all went through.
    if (reportFrameDrawn) {
      const report = reportFrameDrawn;
      reportFrameDrawn = undefined;
      report();
    }
  };
  requestFrame();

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
      if (disposed) return;
      handle.setVoiceState(JSON.stringify(voiceState));
      // The state may have woken the figure.
      if (sleepsSoundly && !handle.sleepsSoundly()) restartFrames();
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
    reportSpeechLoudness: (fromSample, loudness) =>
      heardLoudness.report(fromSample, loudness),
    clearSpeechHeard: () => {
      if (disposed) return;
      heardClock.clear();
      heardLoudness.clear();
      if (!speaking) handle.clearSpeech();
    },
    reportPlaybackStopped: (samplesHeard) => {
      if (disposed) return;
      const cut = heardLoudness.isCutAt(samplesHeard);
      heardClock.clear();
      heardLoudness.clear();
      if (!speaking) handle.clearSpeech();
      if (cut) handle.speechPlaybackStopped();
    },
    setChoices: async (choices) => {
      if (disposed) return;
      const request = ++latestChoices;
      const packageBytes = await readPackage(packageUrl);
      if (disposed || request !== latestChoices) return;
      handle.changeChoices(packageBytes, JSON.stringify(choices));
      await showLook(view);
    },
    setRest: (next) => {
      if (disposed || next === rest) return;
      rest = next;
      // A hidden figure keeps its pose, so it does not change while it fades out.
      if (next !== "hidden") handle.setAsleep(next === "asleep");
      restartFrames();
    },
    lookAtCard: (right, up) => {
      // Its time stands still then: the look would come later, at nothing.
      if (disposed || still || rest === "hidden" || document.hidden) return;
      handle.lookAtCard(right, up);
    },
    setStill: (on) => {
      still = on;
    },
    watchFrames: (onFrame) => {
      reportFrameWork = onFrame;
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
      stopFrames();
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
