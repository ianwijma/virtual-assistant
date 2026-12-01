import { Backdrop } from "../backdrop/Backdrop";
import { Glass, GlassModeProvider } from "../glass";
import type { ViewProps } from "./types";

/**
 * F3: test page, CSS glass over the figure's canvas.
 * STUB: the figure agent fills `data-figure-test-canvas`.
 */
export function FigureGlassView({ seeThrough }: ViewProps) {
  return (
    <GlassModeProvider mode="css">
      <div className="figure-page">
        <div
          style={{ position: "relative", width: 700, height: 440 }}
          data-figure-test-canvas
        >
          {seeThrough ? null : <Backdrop />}
        </div>
      </div>
      <div style={{ position: "absolute", left: 160, top: 120, width: 340 }}>
        <Glass kind="bar" style={{ padding: 16 }}>
          Glass over the figure: not built yet
        </Glass>
      </div>
      <div className="note">figure page: not built yet</div>
    </GlassModeProvider>
  );
}
