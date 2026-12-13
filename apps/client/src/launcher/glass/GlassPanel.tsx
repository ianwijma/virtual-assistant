import {
  type HTMLAttributes,
  useEffect,
  useId,
  useRef,
  useSyncExternalStore,
} from "react";
import "./glass.css";
import { glassRegistry } from "./registry";

function useCanvasDrawing(): boolean {
  return useSyncExternalStore(
    glassRegistry.subscribeDrawing,
    glassRegistry.isDrawing,
  );
}

export interface GlassPanelProps extends HTMLAttributes<HTMLDivElement> {}

/**
 * Clear glass: about half see-through, over our backdrop, which the canvas
 * blurs under it. It paints nothing of its own while the canvas draws; it
 * registers its box. Without the canvas it shows the flat tint.
 */
export function GlassPanel({ className, children, ...rest }: GlassPanelProps) {
  const id = useId();
  const ref = useRef<HTMLDivElement>(null);
  const drawing = useCanvasDrawing();

  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    return glassRegistry.register(id, el);
  }, [id]);

  return (
    <div
      ref={ref}
      data-drawing={drawing}
      className={`launcher-glass-panel ${className ?? ""}`}
      {...rest}
    >
      {children}
    </div>
  );
}

export interface ThickTintProps extends HTMLAttributes<HTMLDivElement> {}

/**
 * Glass over page content, such as the action panel over the list. A canvas
 * cannot read the page, so it is a thicker tint with no blur.
 */
export function ThickTint({ className, children, ...rest }: ThickTintProps) {
  return (
    <div className={`launcher-thick-tint ${className ?? ""}`} {...rest}>
      {children}
    </div>
  );
}
