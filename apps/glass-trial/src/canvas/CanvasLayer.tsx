import { useEffect, useRef } from "react";
import { loadFigure } from "../figure/figure";
import { FigureStage } from "../figure/stage";
import { glassRegistry } from "../glass";
import { recordCanvasDraw } from "../trial/hud";
import { GlassRenderer } from "./GlassRenderer";
import { type GlassTokens, readTokens } from "./tokens";

const reducedMotion = () =>
  window.matchMedia("(prefers-reduced-motion: reduce)").matches ||
  document.documentElement.classList.contains("reduced-motion");

/**
 * F2: the one canvas behind the DOM. It draws our backdrop, the glass of
 * every registered rect over it, and the figure on top. It exists, and draws,
 * only while this view is mounted.
 */
export function CanvasLayer({ figure }: { figure: boolean }) {
  const ref = useRef<HTMLCanvasElement>(null);
  const dirty = useRef(true);
  const talkRef = useRef(figure);
  talkRef.current = figure;
  useEffect(() => {
    dirty.current = true;
  }, [figure]);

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
    let tokens: GlassTokens | null = null;
    let stage: FigureStage | null = null;
    let stopped = false;
    let raf = 0;
    const t0 = performance.now();
    const mark = () => {
      dirty.current = true;
      tokens = null;
    };

    loadFigure()
      .then((f) => {
        if (stopped) return;
        stage = new FigureStage(f);
        stage.setDark(tokens?.dark ?? false);
        dirty.current = true;
      })
      .catch(() => {});

    const size = () => {
      gl.resize(canvas.clientWidth, canvas.clientHeight);
      dirty.current = true;
    };
    size();
    const ro = new ResizeObserver(size);
    ro.observe(canvas);
    const unsub = glassRegistry.subscribe(() => {
      dirty.current = true;
    });
    const mo = new MutationObserver(mark);
    mo.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ["class"],
    });
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    mq.addEventListener("change", mark);

    const loop = (now: number) => {
      raf = requestAnimationFrame(loop);
      const slotEl = talkRef.current
        ? document.querySelector<HTMLElement>("[data-figure-slot]")
        : null;
      const slot = slotEl?.getBoundingClientRect();
      const showFigure = !!stage && !!slot && slot.width > 8;
      const moving = !reducedMotion() || showFigure;
      // Every animation frame while it moves: the owner sees the real cost.
      if (!(dirty.current || moving)) return;
      dirty.current = false;
      if (!tokens) {
        tokens = readTokens();
        stage?.setDark(tokens.dark);
      }
      if (showFigure) stage?.figure.step(now);
      const dbg = window as unknown as { __sat?: number };
      const d0 = performance.now();
      gl.render({
        rects: glassRegistry.getRects(),
        tokens:
          dbg.__sat === undefined ? tokens : { ...tokens, saturate: dbg.__sat },
        time: reducedMotion() ? 0 : (now - t0) / 1000,
        figure: showFigure && stage && slot ? { stage, slot } : null,
        test:
          (window as unknown as { __blurTest?: boolean }).__blurTest === true,
      });
      recordCanvasDraw(performance.now() - d0);
    };
    raf = requestAnimationFrame(loop);

    return () => {
      stopped = true;
      cancelAnimationFrame(raf);
      ro.disconnect();
      mo.disconnect();
      unsub();
      mq.removeEventListener("change", mark);
      stage?.dispose();
      gl.dispose();
    };
  }, []);

  return <canvas ref={ref} className="glass-canvas" />;
}
