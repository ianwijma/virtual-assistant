import { Backdrop } from "../backdrop/Backdrop";
import { GlassModeProvider } from "../glass";
import { Launcher } from "../launcher/Launcher";
import type { ViewProps } from "./types";

/**
 * F2: the same launcher, glass drawn by one WebGL canvas.
 *
 * STUB. In "canvas" mode every <Glass> registers its rect with
 * glassRegistry and paints nothing. The `canvas-stub` class (trial.css)
 * paints the flat tint meanwhile. The canvas layer replaces <Backdrop/>
 * here, draws the figure, the backdrop and the glass under each rect,
 * and the `canvas-stub` class goes away.
 */
export function CanvasGlassView({ talk, seeThrough }: ViewProps) {
  return (
    <GlassModeProvider mode="canvas">
      <div className="canvas-stub">
        <Launcher talk={talk} backdrop={seeThrough ? null : <Backdrop />} />
        <div className="note">canvas form: not built yet</div>
      </div>
    </GlassModeProvider>
  );
}
