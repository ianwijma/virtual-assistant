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
const keyMs: number[] = [];
const stats = { firstPaintMs: 0, firstPaintFrom: "page" as "app" | "page" };
let started = false;

/** Start the frame loop and the key-to-paint probe. Call once. */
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

  document.addEventListener(
    "keydown",
    (e) => {
      const t0 = e.timeStamp;
      const target = e.target as HTMLElement | null;
      if (target?.tagName !== "INPUT") return;
      afterPaint(() => {
        keyMs.push(performance.now() - t0);
        if (keyMs.length > 100) keyMs.shift();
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
  return {
    fps: span > 0 ? ((frames.length - 1) * 1000) / span : 0,
    frameP95: p95(dts),
    keyLast: keyMs.length ? keyMs[keyMs.length - 1] : 0,
    keyP95: p95(keyMs),
    keyCount: keyMs.length,
    firstPaintMs: stats.firstPaintMs,
    firstPaintFrom: stats.firstPaintFrom,
    renderer: webglRenderer(),
    webkit: /AppleWebKit\/([\d.]+)/.exec(navigator.userAgent)?.[1] ?? "?",
  };
}
