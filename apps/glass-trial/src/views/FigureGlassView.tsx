import { type PointerEvent, type ReactNode, useRef, useState } from "react";
import { Backdrop } from "../backdrop/Backdrop";
import { FigureCanvas } from "../figure/FigureCanvas";
import { Glass, GlassModeProvider } from "../glass";
import type { ViewProps } from "./types";

const AREA = { w: 700, h: 440 };

/** A line of main text, one of secondary text and a status chip. */
function Lines(props: { main: string; second: string; chip: ReactNode }) {
  return (
    <div className="ft-lines">
      <div className="ft-main">{props.main}</div>
      <div className="ft-second">{props.second}</div>
      <span className="chip accent">{props.chip}</span>
    </div>
  );
}

/**
 * F3: test page. CSS glass over the figure's own canvas: does the blur
 * follow a moving canvas without stale pixels? The panel can be dragged
 * with the pointer across the figure.
 */
export function FigureGlassView({ seeThrough, dark }: ViewProps) {
  const [pos, setPos] = useState({ x: 190, y: 40 });
  const drag = useRef<{ dx: number; dy: number } | null>(null);
  const PANEL = { w: 250, h: 190 };

  const down = (e: PointerEvent<HTMLDivElement>) => {
    e.currentTarget.setPointerCapture(e.pointerId);
    drag.current = { dx: e.clientX - pos.x, dy: e.clientY - pos.y };
  };
  const move = (e: PointerEvent<HTMLDivElement>) => {
    const d = drag.current;
    if (!d) return;
    setPos({
      x: Math.max(0, Math.min(AREA.w - PANEL.w, e.clientX - d.dx)),
      y: Math.max(0, Math.min(AREA.h - PANEL.h, e.clientY - d.dy)),
    });
  };
  const up = () => {
    drag.current = null;
  };

  return (
    <GlassModeProvider mode="css">
      <div className="figure-page">
        <div
          className="figure-test"
          style={{ width: AREA.w, height: AREA.h }}
          data-figure-test-canvas
        >
          {seeThrough ? null : <Backdrop />}
          <FigureCanvas dark={dark} />
          <Glass
            kind="panel"
            className="ft-panel"
            style={{
              left: pos.x,
              top: pos.y,
              width: PANEL.w,
              height: PANEL.h,
            }}
            onPointerDown={down}
            onPointerMove={move}
            onPointerUp={up}
            onPointerCancel={up}
          >
            <Lines
              main="Panel over the figure"
              second="Drag me across the axolotl"
              chip="Draggable"
            />
          </Glass>
          <Glass
            kind="menu"
            className="ft-menu"
            style={{ right: 28, top: 44, width: 170 }}
          >
            <Lines main="Small menu" second="Ctrl K, Actions" chip="Menu" />
          </Glass>
          <Glass
            kind="bar"
            className="ft-bar"
            style={{ left: 28, right: 28, bottom: 24, height: 64 }}
          >
            <Lines
              main="A bar of glass"
              second="Status and hints"
              chip="Online"
            />
          </Glass>
        </div>
      </div>
    </GlassModeProvider>
  );
}
