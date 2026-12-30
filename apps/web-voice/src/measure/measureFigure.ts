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
   * 95 of 100 times the browser let the page draw again within this time. It asks
   * once for each refresh of the screen, and less often when it cannot keep up.
   */
  slowGapMs: number;
  longestGapMs: number;
}

/** Waits, unless what is measured broke. */
type Wait = (ms: number) => Promise<void>;

const slowest5Percent = (sorted: number[]) =>
  sorted[Math.ceil(sorted.length * 0.95) - 1] ?? 0;

/** Times between two animation frames, until the function it gives is called. */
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

async function watchFrames(
  player: DrivePlayer,
  wait: Wait,
): Promise<FrameTimes> {
  await wait(SETTLE_MS);
  const workMs: number[] = [];
  let wasHidden = document.hidden;
  const onVisibility = () => {
    wasHidden = true;
  };
  document.addEventListener("visibilitychange", onVisibility);
  const startedMs = performance.now();
  player.watchFrames((ms) => workMs.push(ms));
  const stopWatchingGaps = watchGaps();
  let gapsMs: number[] = [];
  try {
    await wait(MEASURED_MS);
  } finally {
    player.watchFrames(null);
    gapsMs = stopWatchingGaps();
    document.removeEventListener("visibilitychange", onVisibility);
  }
  const seconds = (performance.now() - startedMs) / 1000;
  if (wasHidden) {
    throw new Error("the page was not in view all the time. Load it again.");
  }
  if (workMs.length === 0) throw new Error("no frame was drawn");
  const sorted = workMs.sort((a, b) => a - b);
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
  // From then on every frame is drawn on nothing, and takes no time.
  let onContextLost = () => {};
  const contextLost = new Promise<never>((_, reject) => {
    onContextLost = () =>
      reject(new Error("the browser took the graphics away. Load it again."));
  });
  // It is thrown by the wait of that moment, or by the next one.
  contextLost.catch(() => {});
  canvas.addEventListener("webglcontextlost", onContextLost);
  const wait: Wait = (ms) =>
    Promise.race([
      contextLost,
      new Promise<void>((resolve) => setTimeout(resolve, ms)),
    ]);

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
    const atRest = await watchFrames(player, wait);
    onStep("Measuring while it speaks: about half a minute");
    stopSpeaking = speak(player, VOICE_SAMPLE_RATE_HZ);
    return { atRest, speaking: await watchFrames(player, wait) };
  } finally {
    stopSpeaking();
    canvas.removeEventListener("webglcontextlost", onContextLost);
    player?.dispose();
    screenLock?.release().catch(() => {});
  }
}
