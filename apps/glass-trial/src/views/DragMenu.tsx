import { type PointerEvent, useRef, useState } from "react";
import { Glass } from "../glass";

const SIZE = { w: 200, h: 96 };

/**
 * F9: a small glass menu that can be dragged over the launcher and the
 * figure. In the canvas form it is drawn after the figure and blurs it.
 */
export function DragMenu() {
  const [pos, setPos] = useState({ x: 50, y: 150 });
  const drag = useRef<{ dx: number; dy: number } | null>(null);
  const ref = useRef<HTMLDivElement>(null);

  const down = (e: PointerEvent<HTMLDivElement>) => {
    e.currentTarget.setPointerCapture(e.pointerId);
    drag.current = { dx: e.clientX - pos.x, dy: e.clientY - pos.y };
  };
  const move = (e: PointerEvent<HTMLDivElement>) => {
    const d = drag.current;
    const box = ref.current?.offsetParent as HTMLElement | null;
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
    <div
      ref={ref}
      className="drag-menu"
      style={{ left: pos.x, top: pos.y, width: SIZE.w, height: SIZE.h }}
      onPointerDown={down}
      onPointerMove={move}
      onPointerUp={up}
      onPointerCancel={up}
    >
      <Glass kind="menu" className="drag-menu-glass">
        <div className="ft-lines">
          <div className="ft-main">Glass over figure</div>
          <div className="ft-second">Drag me across it</div>
          <span className="chip accent">F9</span>
        </div>
      </Glass>
    </div>
  );
}
