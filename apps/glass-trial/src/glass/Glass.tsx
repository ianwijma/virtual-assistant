import {
  createContext,
  type HTMLAttributes,
  type ReactNode,
  useContext,
  useEffect,
  useId,
  useRef,
  useSyncExternalStore,
} from "react";
import { type GlassKind, glassRegistry } from "./registry";

/** How glass is drawn: by CSS backdrop-filter, or by the WebGL canvas layer. */
export type GlassMode = "css" | "canvas";

const ModeContext = createContext<GlassMode>("css");

export function GlassModeProvider(props: {
  mode: GlassMode;
  children: ReactNode;
}) {
  return (
    <ModeContext.Provider value={props.mode}>
      {props.children}
    </ModeContext.Provider>
  );
}

export function useGlassMode(): GlassMode {
  return useContext(ModeContext);
}

/** The rects of every glass element in canvas mode (for the canvas layer). */
export function useGlassRects() {
  return useSyncExternalStore(glassRegistry.subscribe, glassRegistry.getRects);
}

interface GlassProps extends HTMLAttributes<HTMLDivElement> {
  kind: GlassKind;
}

/**
 * One glass surface. In "css" mode it paints the glass itself (see glass.css).
 * In "canvas" mode it paints nothing and registers its rect, radius and kind.
 */
export function Glass({ kind, className, children, ...rest }: GlassProps) {
  const mode = useGlassMode();
  const id = useId();
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const el = ref.current;
    if (mode !== "canvas" || !el) return;
    return glassRegistry.register(id, el, kind);
  }, [mode, id, kind]);

  return (
    <div
      ref={ref}
      data-glass={kind}
      data-mode={mode}
      className={`glass-surface glass-${kind} ${className ?? ""}`}
      {...rest}
    >
      {children}
    </div>
  );
}
