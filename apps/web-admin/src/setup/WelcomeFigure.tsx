import { Character } from "@heem/ui";
import { useEffect, useRef, useState } from "react";
// The welcome comes before the sign-in, and the server gives figures only to
// signed-in devices, so the panel carries the butterfly itself.
import butterflyUrl from "../../../../figures/butterfly/package/butterfly.zip?url";

/** How often it is checked whether the wave has ended, in milliseconds. */
const WAVE_CHECK_MS = 50;

/**
 * The real butterfly, waving in a loop, on a canvas that holds nothing else.
 * With the device's reduced motion it stands still. Where it cannot
 * be drawn, the placeholder character stands in.
 */
export function WelcomeFigure() {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const dark = window.matchMedia("(prefers-color-scheme: dark)");
    const stillWanted = window.matchMedia("(prefers-reduced-motion: reduce)");
    let stopped = false;
    let stop: (() => void) | undefined;
    // Loaded on its own, so three.js and the core of the figure are fetched
    // for the welcome only.
    import("@heem/figure-view")
      .then(({ createDrivePlayer }) =>
        createDrivePlayer(
          canvas,
          butterflyUrl,
          null,
          { dark: dark.matches },
          () => canvas.setAttribute("data-figure-drawn", "true"),
        ),
      )
      .then((player) => {
        if (stopped) {
          player.dispose();
          return;
        }
        const followTheme = () => player.view.setDark(dark.matches);
        dark.addEventListener("change", followTheme);
        const followMotion = () => player.setStill(stillWanted.matches);
        stillWanted.addEventListener("change", followMotion);
        followMotion();
        // The figure plays a tag only while it speaks. The wave plays once, so
        // it is asked for again each time it has ended.
        player.setVoiceState({ state: "speaking" });
        player.setShownTextChars(0);
        const timer = setInterval(() => {
          if (stillWanted.matches) return;
          const { gesture, queued_tags } = player.status();
          if (gesture !== null || queued_tags > 0) return;
          player.addTagEvent({
            tag: "wave",
            moment: { kind: "at_text_offset", text_offset_chars: 0 },
          });
        }, WAVE_CHECK_MS);
        stop = () => {
          clearInterval(timer);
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
  }, []);

  if (failed) return <Character size={64} />;
  return <canvas ref={canvasRef} style={{ width: 240, height: 176 }} />;
}
