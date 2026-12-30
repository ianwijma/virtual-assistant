// The page `/app/measure-figure.html`: it draws the default figure as on the stage,
// at rest and speaking, and shows how fast this device does that. It needs no
// sign-in and no touch, and nothing of the app runs in it. See
// docs/reference/listening-pages.md.
import "../styles.css";
import { createRoot } from "react-dom/client";
import figurePackageUrl from "../../../../figures/butterfly/package/butterfly.zip?url";
import { type FrameTimes, measureFigure } from "./measureFigure";

/** The figure's size on the stage (AssistantFigure.tsx in packages/app-frame). */
const figureSize = { height: "min(40dvh, 320px)", aspectRatio: "1" };

/** From docs/design/technical/figure/rendering.md, "The budget". */
const MOST_FRAMES_PER_SECOND = 30;
const FRAME_BUDGET_MS = 8;

type Shown =
  | { step: string }
  | { failure: string }
  | { atRest: FrameTimes; speaking: FrameTimes; graphics: string };

/** What draws: a graphics card by name, or a program that stands in for one. */
function graphicsName() {
  const gl = document.createElement("canvas").getContext("webgl2");
  const names = gl?.getExtension("WEBGL_debug_renderer_info");
  const name = names && gl?.getParameter(names.UNMASKED_RENDERER_WEBGL);
  gl?.getExtension("WEBGL_lose_context")?.loseContext();
  return String(name || "not told by the browser");
}

function Times({ title, times }: { title: string; times: FrameTimes }) {
  return (
    <section>
      <h2 className="type-title">{title}</h2>
      <p className="m-[0] text-[2.5rem] leading-[1.2] font-semibold">
        {times.framesDrawnPerSecond.toFixed(1)} frames drawn a second
      </p>
      <p className="m-[0] text-[2.5rem] leading-[1.2] font-semibold">
        {times.slowWorkMs.toFixed(1)} ms of work a frame
      </p>
      <p className="type-body m-[0] text-text-2">
        95 of 100 frames took at most that. Mean {times.meanWorkMs.toFixed(1)}{" "}
        ms, {times.framesDrawn} frames.
      </p>
      <p className="type-body m-[0] text-text-2">
        Between the browser's calls to draw: at most{" "}
        {times.slowGapMs.toFixed(1)} ms, 95 of 100 times. Longest{" "}
        {times.longestGapMs.toFixed(1)} ms.
      </p>
    </section>
  );
}

function FigureMeasurement({ shown }: { shown: Shown }) {
  const { innerWidth, innerHeight, devicePixelRatio } = window;
  return (
    <main className="flex min-h-[100dvh] flex-col items-center gap-6 bg-bg p-6 text-center text-text">
      <canvas id="measured-figure" style={figureSize} />
      {"step" in shown && (
        <>
          <p className="type-title m-[0]" role="status">
            {shown.step}
          </p>
          <p className="type-body m-[0]">
            Look whether the figure stutters. No number here shows that.
          </p>
        </>
      )}
      {"failure" in shown && (
        <p className="type-title" role="alert" data-figure-failure>
          Not measured: {shown.failure}
        </p>
      )}
      {"atRest" in shown && (
        <div
          className="flex flex-col gap-6"
          data-figure-measurement={JSON.stringify(shown)}
        >
          <Times title="At rest" times={shown.atRest} />
          <Times title="Speaking" times={shown.speaking} />
          <p className="type-body m-[0]">
            The budget: at most {MOST_FRAMES_PER_SECOND} frames a second, and{" "}
            {FRAME_BUDGET_MS} ms a frame. Did the figure stutter? No number here
            shows that.
          </p>
          <p className="type-body m-[0]">
            Screen {innerWidth} × {innerHeight}, {devicePixelRatio} pixels to a
            point. Drawn by: {shown.graphics}
          </p>
          <p className="type-body m-[0] [overflow-wrap:anywhere]">
            {navigator.userAgent}
          </p>
        </div>
      )}
    </main>
  );
}

const root = document.getElementById("root");
if (root) {
  const page = createRoot(root);
  const show = (shown: Shown) =>
    page.render(<FigureMeasurement shown={shown} />);
  show({ step: "Loading the figure" });
  const graphics = graphicsName();
  // The canvas is on the page after the first drawing.
  requestAnimationFrame(() =>
    requestAnimationFrame(() => {
      const canvas = document.getElementById("measured-figure");
      measureFigure(canvas as HTMLCanvasElement, figurePackageUrl, (step) =>
        show({ step }),
      ).then(
        (times) => show({ ...times, graphics }),
        (error) => show({ failure: String(error) }),
      );
    }),
  );
}
