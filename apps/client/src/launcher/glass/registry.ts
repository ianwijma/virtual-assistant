/**
 * The contract between the glass panels of the launcher and the canvas that
 * draws them.
 *
 * A <GlassPanel> paints no background and no blur of its own. It registers its
 * box here, and the canvas draws our backdrop and the blurred glass under it.
 *
 * - Rects are in CSS pixels, relative to the viewport (the window).
 * - `radius` is the top-left border radius in CSS pixels (all four are equal).
 * - `getRects()` returns the same array object until something changed.
 * - Every registered element is measured on each animation frame (layout,
 *   scroll, resize and animation all included).
 *
 * The registry also says whether the canvas is drawing. Without WebGL (or
 * with no backdrop mounted) it is not, and a panel shows the flat tint.
 */
export interface GlassRect {
  id: string;
  x: number;
  y: number;
  width: number;
  height: number;
  radius: number;
}

interface Entry {
  el: HTMLElement;
  rect: GlassRect;
}

const entries = new Map<string, Entry>();
const listeners = new Set<() => void>();
const drawingListeners = new Set<() => void>();
let snapshot: GlassRect[] = [];
let raf = 0;
let drawing = false;

function measure(id: string, el: HTMLElement): GlassRect {
  const r = el.getBoundingClientRect();
  const radius = Number.parseFloat(getComputedStyle(el).borderTopLeftRadius);
  return {
    id,
    x: r.left,
    y: r.top,
    width: r.width,
    height: r.height,
    radius: Number.isFinite(radius) ? radius : 0,
  };
}

function same(a: GlassRect, b: GlassRect): boolean {
  return (
    a.x === b.x &&
    a.y === b.y &&
    a.width === b.width &&
    a.height === b.height &&
    a.radius === b.radius
  );
}

function publish() {
  snapshot = [...entries.values()].map((e) => e.rect);
  for (const l of listeners) l();
}

function tick() {
  raf = 0;
  if (entries.size === 0) return;
  let changed = false;
  for (const [id, e] of entries) {
    const next = measure(id, e.el);
    if (!same(next, e.rect)) {
      e.rect = next;
      changed = true;
    }
  }
  if (changed) publish();
  raf = requestAnimationFrame(tick);
}

export const glassRegistry = {
  /** Add an element. Returns the function that removes it. */
  register(id: string, el: HTMLElement): () => void {
    entries.set(id, { el, rect: measure(id, el) });
    publish();
    if (!raf) raf = requestAnimationFrame(tick);
    return () => {
      entries.delete(id);
      publish();
    };
  },
  /** The current rects. Same array object until something changes. */
  getRects(): readonly GlassRect[] {
    return snapshot;
  },
  /** Called after every change. Returns the unsubscribe function. */
  subscribe(listener: () => void): () => void {
    listeners.add(listener);
    return () => listeners.delete(listener);
  },
  /** Whether the canvas is up and drawing the glass. */
  isDrawing(): boolean {
    return drawing;
  },
  setDrawing(next: boolean) {
    if (drawing === next) return;
    drawing = next;
    for (const l of drawingListeners) l();
  },
  subscribeDrawing(listener: () => void): () => void {
    drawingListeners.add(listener);
    return () => drawingListeners.delete(listener);
  },
};
