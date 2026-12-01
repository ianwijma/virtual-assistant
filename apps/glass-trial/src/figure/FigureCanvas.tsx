import { useEffect, useRef } from "react";
import { WebGLRenderer } from "three";
import { loadFigure } from "./figure";
import { FigureStage } from "./stage";

const FRAME_MS = 1000 / 30; // the figure is drawn at 30 frames a second

/**
 * The figure on a transparent canvas of its own, as large as its parent.
 * Used in the launcher's figure slot (F1) and on the test page (F3).
 */
export function FigureCanvas({ dark }: { dark: boolean }) {
  const ref = useRef<HTMLCanvasElement>(null);
  const stage = useRef<FigureStage | null>(null);
  const darkRef = useRef(dark);
  darkRef.current = dark;

  useEffect(() => {
    stage.current?.setDark(dark);
  }, [dark]);

  useEffect(() => {
    const canvas = ref.current;
    if (!canvas) return;
    let stopped = false;
    let raf = 0;
    let cleanup = () => {};
    loadFigure()
      .then((figure) => {
        if (stopped) return;
        const renderer = new WebGLRenderer({
          canvas,
          alpha: true,
          antialias: true,
        });
        renderer.setClearColor(0x000000, 0);
        renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
        const st = new FigureStage(figure);
        st.setDark(darkRef.current);
        stage.current = st;
        const size = () => {
          const w = canvas.clientWidth;
          const h = canvas.clientHeight;
          renderer.setSize(w, h, false);
          if (w > 0 && h > 0) st.setAspect(w / h);
        };
        size();
        const ro = new ResizeObserver(size);
        ro.observe(canvas);
        let last = 0;
        const loop = (now: number) => {
          raf = requestAnimationFrame(loop);
          if (now - last < FRAME_MS - 2) return;
          last = now;
          figure.step(now);
          renderer.render(st.scene, st.camera);
        };
        raf = requestAnimationFrame(loop);
        cleanup = () => {
          ro.disconnect();
          st.dispose();
          stage.current = null;
          renderer.dispose();
          renderer.forceContextLoss();
        };
      })
      .catch(() => {});
    return () => {
      stopped = true;
      cancelAnimationFrame(raf);
      cleanup();
    };
  }, []);

  return (
    <canvas ref={ref} className="figure-canvas" aria-label="The axolotl" />
  );
}
