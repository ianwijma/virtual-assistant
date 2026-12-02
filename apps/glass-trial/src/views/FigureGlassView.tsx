import {
  type PointerEvent,
  type ReactNode,
  useEffect,
  useId,
  useRef,
  useState,
} from "react";
import { Backdrop } from "../backdrop/Backdrop";
import { CanvasLayer } from "../canvas/CanvasLayer";
import { FigureCanvas } from "../figure/FigureCanvas";
import { Glass, GlassModeProvider, glassRegistry } from "../glass";
import type { ViewProps } from "./types";
import { useAutoMove } from "./useAutoMove";

const AREA = { w: 700, h: 440 };
// The left edge of the menu (right 28, width 170) and the top of the bar
// (bottom 24, height 64), as placed below.
const MENU_LEFT = AREA.w - 28 - 170;
const BAR_TOP = AREA.h - 24 - 64;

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
 * The test page (F3): glass over the figure, in both ways, on the same scene.
 * CSS (F1): our backdrop and the figure's own canvas, with backdrop-filter
 * glass over them. Canvas (F2): the one canvas draws the backdrop, the figure
 * in the same place and size, and all the glass after the figure. The page
 * stays mounted across F1 and F2, so the dragged panel stays where it is.
 */
export function FigureGlassView({
  seeThrough,
  dark,
  canvas,
  move: auto,
}: ViewProps & { canvas: boolean }) {
  const [pos, setPos] = useState({ x: 190, y: 40 });
  const drag = useRef<{ dx: number; dy: number } | null>(null);
  const stage = useRef<HTMLDivElement>(null);
  const id = useId();
  const PANEL = { w: 250, h: 190 };
  // The move test: the same room as the drag has.
  useAutoMove(
    auto,
    () => ({
      x: MENU_LEFT - 8 - PANEL.w,
      y: BAR_TOP - 8 - PANEL.h,
    }),
    setPos,
  );

  // Canvas way: the canvas needs the box of the page to draw the backdrop.
  useEffect(() => {
    const el = stage.current;
    if (!canvas || !el) return;
    return glassRegistry.register(id, el, "stage");
  }, [canvas, id]);

  const down = (e: PointerEvent<HTMLDivElement>) => {
    e.currentTarget.setPointerCapture(e.pointerId);
    drag.current = { dx: e.clientX - pos.x, dy: e.clientY - pos.y };
  };
  const move = (e: PointerEvent<HTMLDivElement>) => {
    const d = drag.current;
    if (!d) return;
    setPos({
      // Kept clear of the menu (right) and the bar (bottom): the canvas
      // cannot blur one glass through another, so neither way shows it.
      x: Math.max(0, Math.min(MENU_LEFT - 8 - PANEL.w, e.clientX - d.dx)),
      y: Math.max(0, Math.min(BAR_TOP - 8 - PANEL.h, e.clientY - d.dy)),
    });
  };
  const up = () => {
    drag.current = null;
  };

  return (
    <GlassModeProvider mode={canvas ? "canvas" : "css"}>
      {canvas && <CanvasLayer figure />}
      <div className="figure-page">
        <div
          ref={stage}
          className="figure-test"
          style={{ width: AREA.w, height: AREA.h }}
          data-figure-test-canvas
        >
          {canvas || seeThrough ? null : <Backdrop />}
          <div className="figure-slot" data-figure-slot>
            {canvas ? null : <FigureCanvas dark={dark} />}
          </div>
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
