import { type PointerEvent, useRef, useState } from "react";
import { Glass } from "../glass";
import { useAutoMove } from "./useAutoMove";

const SIZE = { w: 200, h: 96 };

/**
 * F9: a small glass menu that can be dragged over the launcher and the
 * figure, in both ways of drawing. In CSS mode it is backdrop-filter glass
 * over the figure's canvas; in canvas mode it is drawn after the figure and
 * blurs it. The same start, size and clamp in both.
 */
export function DragMenu({ auto }: { auto: boolean }) {
  const [pos, setPos] = useState({ x: 50, y: 150 });
  const drag = useRef<{ dx: number; dy: number } | null>(null);
  useAutoMove(
    auto,
    () => {
      const box = document.querySelector<HTMLElement>(".drag-menu")
        ?.offsetParent as HTMLElement | null;
      return box
        ? { x: box.clientWidth - SIZE.w, y: box.clientHeight - SIZE.h }
        : null;
    },
    setPos,
  );

  const down = (e: PointerEvent<HTMLDivElement>) => {
    e.currentTarget.setPointerCapture(e.pointerId);
    drag.current = { dx: e.clientX - pos.x, dy: e.clientY - pos.y };
  };
  const move = (e: PointerEvent<HTMLDivElement>) => {
    const d = drag.current;
    const box = e.currentTarget.offsetParent as HTMLElement | null;
    if (!d || !box) return;
    setPos({
      x: Math.max(0, Math.min(box.clientWidth - SIZE.w, e.clientX - d.dx)),
      y: Math.max(0, Math.min(box.clientHeight - SIZE.h, e.clientY - d.dy)),
    });
  };
  const up = () => {
    drag.current = null;
  };

  return (
    <Glass
      kind="menu"
      className="drag-menu"
      style={{ left: pos.x, top: pos.y, width: SIZE.w, height: SIZE.h }}
      onPointerDown={down}
      onPointerMove={move}
      onPointerUp={up}
      onPointerCancel={up}
    >
      <div className="ft-lines">
        <div className="ft-main">Glass over figure</div>
        <div className="ft-second">Drag me across it</div>
        <span className="chip accent">F9</span>
      </div>
    </Glass>
  );
}
