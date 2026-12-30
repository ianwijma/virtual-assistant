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
  framesDrawn: number;
  /** What the page drew. The browser does not say what the screen showed. */
  framesDrawnPerSecond: number;
  /** How long the page itself worked on a frame, without the graphics card. */
  meanWorkMs: number;
  /** 95 of 100 frames took at most this long. */
  slowWorkMs: number;
  /**
   * Between two calls of the browser to draw: 95 of 100 were at most this long. It
   * may call and still not show the frame.
   */
  slowGapMs: number;
  longestGapMs: number;
}

/** Waits, unless what is measured broke. */
type Wait = (ms: number) => Promise<void>;

const slowest5Percent = (sorted: number[]) =>
  sorted[Math.ceil(sorted.length * 0.95) - 1] ?? 0;

/** Times between the browser's calls to draw, until the function it gives is called. */
function watchGaps() {
  const gapsMs: number[] = [];
  let lastMs: number | undefined;
  let request = requestAnimationFrame(function next(nowMs) {
    if (lastMs !== undefined) gapsMs.push(nowMs - lastMs);
    lastMs = nowMs;
    request = requestAnimationFrame(next);
  });
  return () => {
    cancelAnimationFrame(request);
    return gapsMs.sort((a, b) => a - b);
  };
}

const graphicsLost = () =>
  new Error("the browser took the graphics away. Load it again.");

async function watchFrames(
  canvas: HTMLCanvasElement,
  player: DrivePlayer,
  wait: Wait,
): Promise<FrameTimes> {
  await wait(SETTLE_MS);
  const workMs: number[] = [];
  const startedMs = performance.now();
  player.watchFrames((ms) => workMs.push(ms));
  const stopWatchingGaps = watchGaps();
  let gapsMs: number[] = [];
  try {
    await wait(MEASURED_MS);
  } finally {
    player.watchFrames(null);
    gapsMs = stopWatchingGaps();
  }
  const seconds = (performance.now() - startedMs) / 1000;
  if (workMs.length === 0) throw new Error("no frame was drawn");
  const sorted = workMs.sort((a, b) => a - b);
  // Its event may still be on the way. This gives the context the figure has.
  if (canvas.getContext("webgl2")?.isContextLost() !== false) {
    throw graphicsLost();
  }
  return {
    framesDrawn: sorted.length,
    framesDrawnPerSecond: sorted.length / seconds,
    meanWorkMs: sorted.reduce((sum, ms) => sum + ms, 0) / sorted.length,
    slowWorkMs: slowest5Percent(sorted),
    slowGapMs: slowest5Percent(gapsMs),
    longestGapMs: gapsMs.at(-1) ?? 0,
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
  let breakOff: (error: Error) => void = () => {};
  const broken = new Promise<never>((_, reject) => {
    breakOff = reject;
  });
  // It is thrown by the wait of that moment, or by the next one.
  broken.catch(() => {});
  const wait: Wait = (ms) =>
    Promise.race([
      broken,
      new Promise<void>((resolve) => setTimeout(resolve, ms)),
    ]);
  // From then on every frame is drawn on nothing, and takes no time.
  const onContextLost = () => breakOff(graphicsLost());
  canvas.addEventListener("webglcontextlost", onContextLost);
  // A page out of view draws nothing, and begins anew when it is back.
  const onVisibility = () =>
    breakOff(
      new Error("the page was not in view all the time. Load it again."),
    );
  if (document.hidden) onVisibility();
  document.addEventListener("visibilitychange", onVisibility);

  // The screen must stay on. Where that cannot be asked, a touch does it.
  const screenLock = await navigator.wakeLock
    ?.request("screen")
    .catch(() => undefined);
  let player: DrivePlayer | undefined;
  let stopSpeaking = () => {};
  try {
    const { createDrivePlayer, VOICE_SAMPLE_RATE_HZ } = await import(
      "@heem/figure-view"
    );
    player = await createDrivePlayer(canvas, packageUrl, null);
    player.setVoiceState({ state: "idle" });
    onStep("Measuring at rest: about half a minute");
    const atRest = await watchFrames(canvas, player, wait);
    onStep("Measuring while it speaks: about half a minute");
    stopSpeaking = speak(player, VOICE_SAMPLE_RATE_HZ);
    return { atRest, speaking: await watchFrames(canvas, player, wait) };
  } finally {
    stopSpeaking();
    canvas.removeEventListener("webglcontextlost", onContextLost);
    document.removeEventListener("visibilitychange", onVisibility);
    player?.dispose();
    screenLock?.release().catch(() => {});
  }
}
