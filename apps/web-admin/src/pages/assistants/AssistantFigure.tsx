import { Sparkle } from "@heem/assets/icons";
import { Icon } from "@heem/ui";
import { useEffect, useRef, useState } from "react";
// The figures the server ships (see `figures.ts`). No message gives the panel
// a package, so it carries them itself, as the welcome does; each is fetched
// only when it is drawn.
import axolotlUrl from "../../../../../figures/axolotl/package/axolotl.zip?url";
import beeUrl from "../../../../../figures/bee/package/bee.zip?url";
import butterflyUrl from "../../../../../figures/butterfly/package/butterfly.zip?url";

const packageUrls: Record<string, string> = {
  axolotl: axolotlUrl,
  bee: beeUrl,
  butterfly: butterflyUrl,
};

/** The box the character card gives its figure. */
const box = { width: "var(--size)", height: "var(--size)" };

/**
 * The view leaves room around a figure for its gestures. It makes none here,
 * so the canvas reaches past the box by that room and the figure fills it.
 */
const canvasBox = {
  width: "calc(var(--size) * 1.7)",
  height: "calc(var(--size) * 1.7)",
  margin: "calc(var(--size) * -0.35)",
  maxWidth: "none",
};

/**
 * The whole figure an assistant has, for its card (decision 686). An icon
 * stands in for no figure, and for one that cannot be drawn here.
 */
export function AssistantFigure({
  figure,
  choices,
}: {
  figure: string;
  /** What is chosen on the figure, such as its colour, by option name. */
  choices: Record<string, string>;
}) {
  const url = packageUrls[figure];
  const chosen = JSON.stringify(choices);
  const stand = (
    <span
      className="flex items-center justify-center rounded-full bg-accent-soft text-accent-text"
      style={box}
    >
      <Icon icon={Sparkle} />
    </span>
  );
  // A canvas keeps its graphics context, so another figure or colour gets a
  // new one.
  return url === undefined ? (
    stand
  ) : (
    <FigureCanvas
      key={`${url} ${chosen}`}
      figure={figure}
      url={url}
      chosen={chosen}
      stand={stand}
    />
  );
}

function FigureCanvas({
  figure,
  url,
  chosen,
  stand,
}: {
  figure: string;
  url: string;
  /** The choices as JSON, so that the same choices do not draw it again. */
  chosen: string;
  stand: React.ReactNode;
}) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const dark = window.matchMedia("(prefers-color-scheme: dark)");
    const stillWanted = window.matchMedia("(prefers-reduced-motion: reduce)");
    let stopped = false;
    let stop: (() => void) | undefined;
    // The panel carries the package, so its version and hash are not needed.
    const reference = {
      id: figure,
      version: "",
      hash: "",
      options: JSON.parse(chosen) as Record<string, string>,
    };
    import("@heem/figure-view")
      .then(({ createDrivePlayer }) =>
        createDrivePlayer(canvas, url, reference, { dark: dark.matches }, () =>
          canvas.setAttribute("data-figure-drawn", "true"),
        ),
      )
      .then((player) => {
        if (stopped) {
          player.dispose();
          return;
        }
        const followTheme = () => player.view.setDark(dark.matches);
        const followMotion = () => player.setStill(stillWanted.matches);
        dark.addEventListener("change", followTheme);
        stillWanted.addEventListener("change", followMotion);
        followMotion();
        stop = () => {
          dark.removeEventListener("change", followTheme);
          stillWanted.removeEventListener("change", followMotion);
          player.dispose();
        };
      })
      .catch(() => {
        if (!stopped) setFailed(true);
      });
    return () => {
      stopped = true;
      stop?.();
    };
  }, [figure, url, chosen]);
  if (failed) return stand;
  return <canvas ref={canvasRef} style={canvasBox} />;
}
