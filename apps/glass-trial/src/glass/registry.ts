/**
 * The glass contract between the launcher and a glass drawing layer.
 *
 * In "canvas" mode a <Glass> element draws no background and no blur. It
 * registers itself here instead. The WebGL layer reads `getRects()` once per
 * frame (or subscribes) and draws the frosted glass under each rect itself.
 *
 * - Rects are in CSS pixels, relative to the viewport (the window).
 * - `radius` is the top-left border radius in CSS pixels (all four are equal).
 * - `kind` says how thick to draw it: "panel" sits over the backdrop and gets
 *   its blur; "menu" and "bar" float above the panel and the figure and blur
 *   what the canvas drew under them. Page content, such as the list, cannot
 *   be read by a canvas, so a menu over it also gets a thicker tint.
 * - "stage" is not glass: it is the box of the test page, where the canvas
 *   draws the backdrop and the figure. Every glass element is then drawn
 *   after the figure (the panel too), over a blur of what is under it.
 * - `getRects()` returns the same array object until something changed, so it
 *   is safe to compare by reference.
 * - The registry measures every registered element on each animation frame
 *   (layout, scroll, resize and animation all included).
 */
export type GlassKind = "panel" | "menu" | "bar" | "stage";

export interface GlassRect {
  id: string;
  kind: GlassKind;
  x: number;
  y: number;
  width: number;
  height: number;
  radius: number;
}

interface Entry {
  el: HTMLElement;
  kind: GlassKind;
  rect: GlassRect;
}

const entries = new Map<string, Entry>();
const listeners = new Set<() => void>();
let snapshot: GlassRect[] = [];
let raf = 0;

function measure(id: string, el: HTMLElement, kind: GlassKind): GlassRect {
  const r = el.getBoundingClientRect();
  const radius = Number.parseFloat(getComputedStyle(el).borderTopLeftRadius);
  return {
    id,
    kind,
    x: r.left,
    y: r.top,
    width: r.width,
    height: r.height,
    radius: Number.isFinite(radius) ? radius : 0,
  };
}

function same(a: GlassRect, b: GlassRect): boolean {
  return (
    a.kind === b.kind &&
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
    const next = measure(id, e.el, e.kind);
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
  register(id: string, el: HTMLElement, kind: GlassKind): () => void {
    entries.set(id, { el, kind, rect: measure(id, el, kind) });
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
};
