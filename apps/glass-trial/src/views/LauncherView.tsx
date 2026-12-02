import { Backdrop } from "../backdrop/Backdrop";
import { CanvasLayer } from "../canvas/CanvasLayer";
import { FigureCanvas } from "../figure/FigureCanvas";
import { GlassModeProvider } from "../glass";
import { Launcher } from "../launcher/Launcher";
import { DragMenu } from "./DragMenu";
import type { ViewProps } from "./types";

/**
 * F1 and F2: ONE launcher, kept mounted across both. Only the glass mode and
 * the drawing layer behind it change: CSS backdrop-filter with our backdrop
 * and the figure's own canvas (F1), or one WebGL canvas behind the DOM that
 * draws the backdrop, the panel's glass, the figure and the glass above them
 * (F2). The query, the selection, the scroll and the menu stay as they are.
 */
export function LauncherView(
  props: ViewProps & { canvas: boolean; overFigure: boolean },
) {
  const { talk, seeThrough, dark, canvas, overFigure, move } = props;
  return (
    <GlassModeProvider mode={canvas ? "canvas" : "css"}>
      {canvas && <CanvasLayer figure={talk} />}
      <Launcher
        talk={talk}
        backdrop={!canvas && !seeThrough ? <Backdrop /> : null}
        figure={!canvas && talk ? <FigureCanvas dark={dark} /> : null}
        extra={overFigure ? <DragMenu auto={move} /> : null}
      />
    </GlassModeProvider>
  );
}
