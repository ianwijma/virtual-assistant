import type { Bridge, DeviceFigurePackage } from "@heem/bridge";
import {
  createDrivePlayer,
  type DrivePlayer,
  VOICE_SAMPLE_RATE_HZ,
} from "@heem/figure-view";
import { useEffect, useRef, useState } from "react";

/** The size the figure and its stand-in are drawn at. */
const figureSize = { height: "min(40dvh, 320px)", aspectRatio: "1" };

/** A soft shape for an assistant without a figure, or while it loads. */
function FigureFallback() {
  return <div className="rounded-full bg-accent-soft" style={figureSize} />;
}

/** The package loaded last, kept across mounts, keyed by assistant and hash. */
let loaded: { assistantId: string; packageHash?: string; url: string } | null =
  null;

/**
 * The address of the assistant's figure package, an object URL read from the
 * device store (`device_copy.figure_package_read`). `null` while it loads and
 * when the assistant keeps no package.
 */
function useFigurePackageUrl(
  bridge: Bridge,
  assistantId: string,
): string | null {
  const [url, setUrl] = useState<string | null>(
    loaded?.assistantId === assistantId ? loaded.url : null,
  );
  // Bumped when the core stores a package for this assistant: read it again.
  const [storedCount, setStoredCount] = useState(0);
  useEffect(() => {
    if (assistantId === "") return;
    return bridge.on("device_copy.figure_package_changed", (body) => {
      if (body.assistant_id === assistantId)
        setStoredCount((count) => count + 1);
    });
  }, [bridge, assistantId]);
  useEffect(() => {
    setUrl(loaded?.assistantId === assistantId ? loaded.url : null);
    if (assistantId === "") return;
    let stopped = false;
    bridge
      .request("device_copy.figure_package_read", { assistant_id: assistantId })
      .then((answer) => {
        const body = answer.body as DeviceFigurePackage;
        if (stopped) return;
        // The assistant keeps no package now: drop the one shown before.
        if (body.package_base64 === undefined) {
          if (loaded?.assistantId === assistantId) {
            URL.revokeObjectURL(loaded.url);
            loaded = null;
          }
          setUrl(null);
          return;
        }
        // The same package as the one already loaded: keep its address.
        if (
          loaded?.assistantId === assistantId &&
          loaded.packageHash === body.package_hash
        ) {
          setUrl(loaded.url);
          return;
        }
        const text = atob(body.package_base64);
        const bytes = new Uint8Array(text.length);
        for (let i = 0; i < text.length; i++) bytes[i] = text.charCodeAt(i);
        const made = URL.createObjectURL(
          new Blob([bytes], { type: "application/zip" }),
        );
        // A player reads its package when it starts, so the old address may go.
        if (loaded) URL.revokeObjectURL(loaded.url);
        loaded = { assistantId, packageHash: body.package_hash, url: made };
        setUrl(made);
      })
      .catch(() => {});
    return () => {
      stopped = true;
    };
  }, [bridge, assistantId, storedCount]);
  return url;
}

/**
 * The assistant's figure, driven by the server: `voice.state` sets what it
 * is doing and `character.tag` plays the tags of the reply. Without a package,
 * or when it cannot be drawn, a soft shape stands in.
 */
export function AssistantFigure({
  bridge,
  assistantId,
  shownReply,
}: {
  bridge: Bridge;
  assistantId: string;
  /**
   * The newest assistant line of the transcript on the page, as committed:
   * its id and its length in characters (code points, as the server counts).
   * Missing while no transcript is shown.
   */
  shownReply?: { id: string; chars: number };
}) {
  const packageUrl = useFigurePackageUrl(bridge, assistantId);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const [failed, setFailed] = useState(false);
  const shownRef = useRef(shownReply);
  const reportRef = useRef<(() => void) | null>(null);
  const shownId = shownReply?.id;
  const shownChars = shownReply?.chars;
  // Runs after the transcript is committed, so the count never runs ahead of
  // the text on the page.
  useEffect(() => {
    shownRef.current = shownReply;
    reportRef.current?.();
  }, [shownId, shownChars]);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!packageUrl || !canvas) return;
    setFailed(false);
    canvas.removeAttribute("data-figure-drawn");
    let stopped = false;
    let player: DrivePlayer | null = null;
    const stops: (() => void)[] = [];
    createDrivePlayer(canvas, packageUrl, null)
      .then((made) => {
        if (stopped) {
          made.dispose();
          return;
        }
        player = made;
        // The model is loaded; after two frames of the loop the canvas holds
        // a drawn figure. The joined run reads this mark.
        requestAnimationFrame(() =>
          requestAnimationFrame(() => {
            if (!stopped) canvas.setAttribute("data-figure-drawn", "true");
          }),
        );
        // How many characters of the reply the page shows (the committed
        // chat text, tags removed): the tags at a text offset fire when the
        // count reaches them. Nothing is reported while no transcript is
        // shown: the driver then fires the tags when the reply ends.
        reportRef.current = () => {
          const shown = shownRef.current;
          if (shown) made.setShownTextChars(shown.chars);
        };
        reportRef.current();
        stops.push(
          bridge.on("voice.state", (body) => {
            made.setVoiceState(body);
            if (body.state !== "speaking") made.clearSpeechHeard();
          }),
          // The device plays the speech; each report of how much was heard is
          // the audio clock the figure's tags fire by.
          bridge.on("voice.played", (body) =>
            body.playback_stopped
              ? made.clearSpeechHeard()
              : made.reportSpeechHeard(
                  body.samples_played,
                  VOICE_SAMPLE_RATE_HZ,
                ),
          ),
          bridge.on("character.tag", (body) => made.addTagEvent(body)),
        );
      })
      .catch(() => setFailed(true));
    return () => {
      stopped = true;
      for (const stop of stops) stop();
      reportRef.current = null;
      player?.dispose();
    };
  }, [bridge, packageUrl]);

  if (!packageUrl || failed) return <FigureFallback />;
  // The assistant and the package the canvas draws, for the joined run to read.
  return (
    <canvas
      ref={canvasRef}
      style={figureSize}
      data-assistant-id={assistantId}
      data-figure-package={packageUrl}
    />
  );
}
