// The measuring code of the trial. Tiny on purpose.
import { invoke } from "@tauri-apps/api/core";

export interface TrialInfo {
  opaque: boolean;
  /** Milliseconds since the Rust process started, at the moment of the call. */
  sinceStartMs: number;
}

/** After the next frame has been painted (rAF, then a task after it). */
function afterPaint(fn: () => void) {
  requestAnimationFrame(() => {
    const ch = new MessageChannel();
    ch.port1.onmessage = fn;
    ch.port2.postMessage(0);
  });
}

function p95(values: number[]): number {
  if (values.length === 0) return 0;
  const s = [...values].sort((a, b) => a - b);
  return s[Math.min(s.length - 1, Math.floor(s.length * 0.95))];
}

const frames: { t: number; dt: number }[] = [];
/** Key-to-results samples, kept apart for each view. */
const keyByView: Record<string, number[]> = {};
let view = "css";
const stats = { firstPaintMs: 0, firstPaintFrom: "page" as "app" | "page" };
let started = false;

/** The canvas's own draws: when, and the CPU time of the draw call. */
const draws: { t: number; ms: number }[] = [];
export function recordCanvasDraw(ms: number) {
  const now = performance.now();
  draws.push({ t: now, ms });
  while (draws.length > 0 && now - draws[0].t > 2000) draws.shift();
}

/** A new view: its samples start empty, so its p95 is its own. */
export function setHudView(v: string) {
  view = v;
  keyByView[v] = [];
  resetPending();
  frames.length = 0;
  draws.length = 0;
}

/** The key-to-results samples of the current view (a copy). */
export function keySamples(): number[] {
  return [...(keyByView[view] ?? [])];
}

/** Start the current view's key samples empty (the type test does this). */
export function resetKeySamples() {
  keyByView[view] = [];
  resetPending();
}

// A key press waits for the results of its query: it is timed to the first
// frame painted after those results have been committed.
const pending: { t0: number; query: string; view: string }[] = [];
// Goes up at every reset, so a late callback can tell it is stale.
let epoch = 0;

function resetPending() {
  pending.length = 0;
  epoch++;
}

/** The launcher calls this after the results of `query` are in the DOM. */
export function resultsCommitted(query: string) {
  const now = performance.now();
  while (pending.length > 0 && now - pending[0].t0 > 3000) pending.shift();
  const at = pending.findIndex((p) => p.query === query);
  if (at < 0) return;
  // Earlier keys were answered by this commit too (deferred values skip).
  const done = pending.splice(0, at + 1);
  const at0 = epoch;
  afterPaint(() => {
    // The view changed in between: these belong to the old samples.
    if (at0 !== epoch) return;
    const end = performance.now();
    for (const p of done) {
      const list = keyByView[p.view] ?? [];
      list.push(end - p.t0);
      if (list.length > 100) list.shift();
      keyByView[p.view] = list;
    }
  });
}

/** Start the frame loop and the key-to-results probe. Call once. */
export function startHud() {
  if (started) return;
  started = true;

  let last = performance.now();
  const loop = (now: number) => {
    frames.push({ t: now, dt: now - last });
    last = now;
    while (frames.length > 0 && now - frames[0].t > 2000) frames.shift();
    requestAnimationFrame(loop);
  };
  requestAnimationFrame(loop);

  let keyT0 = 0;
  document.addEventListener(
    "keydown",
    (e) => {
      if ((e.target as HTMLElement | null)?.tagName === "INPUT")
        keyT0 = e.timeStamp;
    },
    true,
  );
  // The input event carries the new query of that key.
  document.addEventListener(
    "input",
    (e) => {
      const target = e.target as HTMLInputElement | null;
      if (target?.tagName !== "INPUT") return;
      pending.push({
        t0: keyT0 || e.timeStamp,
        query: target.value,
        view,
      });
    },
    true,
  );

  afterPaint(async () => {
    stats.firstPaintMs = performance.now();
    try {
      const info = await invoke<TrialInfo>("trial_info");
      stats.firstPaintMs = info.sinceStartMs;
      stats.firstPaintFrom = "app";
    } catch {
      // Not inside Tauri: keep the page-based time.
    }
  });
}

let rendererName: string | null = null;

/**
 * Which renderer WebGL reports. WebGL can fall back to software drawing with
 * no error, so the owner must be able to see it (llvmpipe, SwiftShader).
 */
export function webglRenderer(): string {
  if (rendererName !== null) return rendererName;
  rendererName = "unknown";
  try {
    const gl = document.createElement("canvas").getContext("webgl2");
    if (gl) {
      const ext = gl.getExtension("WEBGL_debug_renderer_info");
      const name = ext
        ? gl.getParameter(ext.UNMASKED_RENDERER_WEBGL)
        : undefined;
      if (typeof name === "string" && name) rendererName = name;
      else rendererName = "unknown";
      gl.getExtension("WEBGL_lose_context")?.loseContext();
    } else rendererName = "none (WebGL 2 did not start)";
  } catch {
    rendererName = "unknown";
  }
  return rendererName;
}

export function readHud() {
  const dts = frames.map((f) => f.dt);
  const span =
    frames.length > 1 ? frames[frames.length - 1].t - frames[0].t : 0;
  const keyMs = keyByView[view] ?? [];
  const now = performance.now();
  const recent = draws.filter((d) => now - d.t <= 2000);
  const live = recent.length > 1 && now - recent[recent.length - 1].t < 1000;
  const dspan = live ? recent[recent.length - 1].t - recent[0].t : 0;
  return {
    /** The page's own frame rate (a requestAnimationFrame loop). */
    fps: span > 0 ? ((frames.length - 1) * 1000) / span : 0,
    frameP95: p95(dts),
    /** The canvas's draws per second and the CPU time of a draw call. */
    // In the canvas view an idle canvas shows 0; other views show nothing.
    canvasFps:
      dspan > 0
        ? ((recent.length - 1) * 1000) / dspan
        : view === "canvas"
          ? 0
          : null,
    canvasMs: live ? recent.reduce((a, d) => a + d.ms, 0) / recent.length : 0,
    canvasP95: live ? p95(recent.map((d) => d.ms)) : 0,
    keyLast: keyMs.length ? keyMs[keyMs.length - 1] : 0,
    keyP95: p95(keyMs),
    keyCount: keyMs.length,
    firstPaintMs: stats.firstPaintMs,
    firstPaintFrom: stats.firstPaintFrom,
    renderer: webglRenderer(),
    webkit: /AppleWebKit\/([\d.]+)/.exec(navigator.userAgent)?.[1] ?? "?",
  };
}
