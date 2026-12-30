import type { DrivePlayer } from "@heem/figure-view";

const MEASURED_MS = 30_000;
/** Before each of the two: the figure comes to rest, or begins to speak. */
const SETTLE_MS = 3000;

/** As the page's core tells it while speech plays: every 100 ms. */
const REPORT_EVERY_MS = 100;
/** One value of loudness stands for 20 ms. */
const LOUDNESS_MS = 20;
/** Values in one report: a little further than the next report. */
const LOUDNESS_VALUES = 15;

export interface FrameTimes {
  frames: number;
  framesPerSecond: number;
  /** How long the page itself worked on a frame, without the graphics card. */
  meanFrameMs: number;
  /** 95 of 100 frames took at most this long. */
  slowFrameMs: number;
}

const sleep = (ms: number) =>
  new Promise<void>((resolve) => setTimeout(resolve, ms));

async function watchFrames(player: DrivePlayer): Promise<FrameTimes> {
  await sleep(SETTLE_MS);
  const workMs: number[] = [];
  let wasHidden = document.hidden;
  const onVisibility = () => {
    wasHidden = true;
  };
  document.addEventListener("visibilitychange", onVisibility);
  const startedMs = performance.now();
  player.watchFrames((ms) => workMs.push(ms));
  await sleep(MEASURED_MS);
  player.watchFrames(null);
  const seconds = (performance.now() - startedMs) / 1000;
  document.removeEventListener("visibilitychange", onVisibility);
  if (wasHidden) {
    throw new Error("the page was not in view all the time. Load it again.");
  }
  if (workMs.length === 0) throw new Error("no frame was drawn");
  const sorted = workMs.sort((a, b) => a - b);
  return {
    frames: sorted.length,
    framesPerSecond: sorted.length / seconds,
    meanFrameMs: sorted.reduce((sum, ms) => sum + ms, 0) / sorted.length,
    slowFrameMs: sorted[Math.ceil(sorted.length * 0.95) - 1] ?? 0,
  };
}

/** About as loud as speech: four syllables a second, and a pause every three. */
function loudnessAt(ms: number) {
  if (ms % 3000 > 2600) return 0;
  return 0.15 * Math.abs(Math.sin((ms / 250) * Math.PI));
}

/** The figure speaks, without a sound, until the function it gives is called. */
function speak(player: DrivePlayer, sampleRateHz: number) {
  const startedMs = performance.now();
  const samplesAt = (ms: number) => Math.round((ms * sampleRateHz) / 1000);
  player.setVoiceState({ state: "speaking" });
  const timer = setInterval(() => {
    const nowMs = performance.now() - startedMs;
    const loudness = Array.from({ length: LOUDNESS_VALUES }, (_, index) =>
      loudnessAt(nowMs + index * LOUDNESS_MS),
    );
    player.reportSpeechLoudness(samplesAt(nowMs), loudness);
    player.reportSpeechHeard(samplesAt(nowMs), sampleRateHz);
  }, REPORT_EVERY_MS);
  return () => clearInterval(timer);
}

/** Draw the figure at rest and speaking, and time the frames of both. */
export async function measureFigure(
  canvas: HTMLCanvasElement,
  packageUrl: string,
  onStep: (step: string) => void,
) {
  // The screen must stay on. Where that cannot be asked, a touch does it.
  const screenLock = await navigator.wakeLock
    ?.request("screen")
    .catch(() => undefined);
  const { createDrivePlayer, VOICE_SAMPLE_RATE_HZ } = await import(
    "@heem/figure-view"
  );
  const player = await createDrivePlayer(canvas, packageUrl, null);
  try {
    player.setVoiceState({ state: "idle" });
    onStep("Measuring at rest: about half a minute");
    const atRest = await watchFrames(player);
    onStep("Measuring while it speaks: about half a minute");
    const stopSpeaking = speak(player, VOICE_SAMPLE_RATE_HZ);
    try {
      return { atRest, speaking: await watchFrames(player) };
    } finally {
      stopSpeaking();
    }
  } finally {
    player.dispose();
    screenLock?.release().catch(() => {});
  }
}
