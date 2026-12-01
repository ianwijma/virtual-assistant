import { CanvasLayer } from "../canvas/CanvasLayer";
import { GlassModeProvider } from "../glass";
import { Launcher } from "../launcher/Launcher";
import type { ViewProps } from "./types";

/**
 * F2: the same launcher, glass drawn by one WebGL canvas behind the DOM. In
 * "canvas" mode every <Glass> paints no background and registers its rect;
 * the canvas draws our backdrop, the glass under each rect and the figure.
 */
export function CanvasGlassView({ talk }: ViewProps) {
  return (
    <GlassModeProvider mode="canvas">
      <CanvasLayer talk={talk} />
      <Launcher talk={talk} backdrop={null} />
    </GlassModeProvider>
  );
}
