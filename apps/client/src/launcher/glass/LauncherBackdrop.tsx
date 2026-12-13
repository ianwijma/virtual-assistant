import { useEffect, useRef } from "react";
import { GlassRenderer } from "./GlassRenderer";
import "./glass.css";
import { glassRegistry } from "./registry";
import { type GlassTokens, readTokens } from "./tokens";

const reducedMotion = () =>
  window.matchMedia("(prefers-reduced-motion: reduce)").matches;

/**
 * The one canvas behind the launcher. It draws our backdrop and the blurred
 * glass of every registered <GlassPanel>. With reduced motion the backdrop is
 * still and is drawn only when something changed. If WebGL does not start, the
 * panels show the flat tint.
 */
export function LauncherBackdrop() {
  const ref = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = ref.current;
    if (!canvas) return;
    let gl: GlassRenderer;
    try {
      gl = new GlassRenderer(canvas);
    } catch (e) {
      console.error("WebGL did not start", e);
      return;
    }
    glassRegistry.setDrawing(true);
    let tokens: GlassTokens | null = null;
    let dirty = true;
    let raf = 0;
    const t0 = performance.now();
    const mark = () => {
      dirty = true;
      tokens = null;
    };
    const size = () => {
      gl.resize(canvas.clientWidth, canvas.clientHeight);
      dirty = true;
    };
    size();
    const ro = new ResizeObserver(size);
    ro.observe(canvas);
    const unsub = glassRegistry.subscribe(() => {
      dirty = true;
    });
    const mo = new MutationObserver(mark);
    mo.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ["class"],
    });
    const queries = [
      "(prefers-color-scheme: dark)",
      "(prefers-reduced-transparency: reduce)",
    ].map((q) => window.matchMedia(q));
    for (const mq of queries) mq.addEventListener("change", mark);
    const onLost = (event: Event) => {
      event.preventDefault();
      glassRegistry.setDrawing(false);
    };
    canvas.addEventListener("webglcontextlost", onLost);

    const loop = (now: number) => {
      raf = requestAnimationFrame(loop);
      const still = reducedMotion();
      if (!(dirty || !still)) return;
      dirty = false;
      if (!tokens) tokens = readTokens();
      gl.render({
        rects: glassRegistry.getRects(),
        tokens,
        time: still ? 0 : (now - t0) / 1000,
      });
    };
    raf = requestAnimationFrame(loop);

    return () => {
      cancelAnimationFrame(raf);
      ro.disconnect();
      mo.disconnect();
      unsub();
      for (const mq of queries) mq.removeEventListener("change", mark);
      canvas.removeEventListener("webglcontextlost", onLost);
      glassRegistry.setDrawing(false);
      gl.dispose();
    };
  }, []);

  return <canvas ref={ref} className="launcher-glass-canvas" />;
}
