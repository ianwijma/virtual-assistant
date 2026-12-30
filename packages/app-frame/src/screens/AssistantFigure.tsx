import type {
  Bridge,
  DeviceFigurePackage,
  FigurePackageRef,
} from "@heem/bridge";
import type { DrivePlayer, FigureRest } from "@heem/figure-view";
import { type CSSProperties, useEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { type SeenCards, whereFrom } from "../chat/seenCards";
import { followVoiceState } from "./lastVoiceState";

/** The size the figure and its stand-in are drawn at. */
const figureSize = { height: "min(40dvh, 320px)", aspectRatio: "1" };

/**
 * The head on a still picture, for the face circle: this square of the
 * picture, as shares of its width. It holds the head of every figure.
 */
const headOnPicture = { left: 0.24, top: 0.14, size: 0.54 };

/**
 * The shortest time between two tries to draw the figure when the browser
 * takes the graphics away and gives them back.
 */
const RETRY_GAP_MS = 10_000;

/** A soft shape for an assistant without a figure, or while it loads. */
function FigureFallback({ style }: { style: CSSProperties }) {
  return <div className="rounded-full bg-accent-soft" style={style} />;
}

/**
 * The still picture from the figure's package, until the figure is drawn and
 * where it cannot be. A package without one gives the soft shape. It lies over
 * the canvas, which keeps its place in the layout, so nothing moves when it
 * goes. Its mark is its own: scripts wait for the marks of the canvas.
 */
function StillFigure({
  shown,
  face,
  style: size,
  afterShape,
}: {
  shown: LoadedFigure;
  face: boolean;
  style: CSSProperties;
  /** The soft shape stood here: it stays until the picture is read. */
  afterShape: boolean;
}) {
  const style: CSSProperties = { ...size, position: "absolute" };
  // `undefined` while it is read, `null` when there is none.
  const [pictureUrl, setPictureUrl] = useState<string | null>();
  useEffect(() => {
    let stopped = false;
    let made: string | undefined;
    import("@heem/figure-view")
      .then(({ readStillPicture }) =>
        readStillPicture(shown.url, shown.figure.choices),
      )
      .catch(() => null)
      .then((picture) => {
        if (stopped) return;
        if (picture) made = URL.createObjectURL(picture);
        setPictureUrl(made ?? null);
      });
    return () => {
      stopped = true;
      if (made !== undefined) URL.revokeObjectURL(made);
    };
  }, [shown]);

  if (pictureUrl === null || (pictureUrl === undefined && afterShape))
    return <FigureFallback style={style} />;
  if (pictureUrl === undefined) return null;
  if (!face)
    return (
      <img
        alt=""
        src={pictureUrl}
        style={{ ...style, maxWidth: "none" }}
        data-figure-still
      />
    );
  const { left, top, size: share } = headOnPicture;
  return (
    <div className="overflow-hidden rounded-full bg-accent-soft" style={style}>
      <img
        alt=""
        src={pictureUrl}
        style={{
          position: "absolute",
          maxWidth: "none",
          width: `${100 / share}%`,
          left: `${(-100 * left) / share}%`,
          top: `${(-100 * top) / share}%`,
        }}
        data-figure-still
      />
    </div>
  );
}

/** The figure of an assistant: which one, the choices made, and its package. */
interface LoadedFigure {
  assistantId: string;
  figure: FigurePackageRef;
  /** The package, as an object URL. */
  url: string;
}

/** The figure loaded last, kept across mounts. */
let loaded: LoadedFigure | null = null;

/** Whether two references choose the same for every option. */
function sameChoices(a: FigurePackageRef, b: FigurePackageRef): boolean {
  const names = new Set([...Object.keys(a.choices), ...Object.keys(b.choices)]);
  return [...names].every((name) => a.choices[name] === b.choices[name]);
}

/**
 * The assistant's figure, read from the device store
 * (`device_copy.figure_package_read`). `null` while it loads and when the
 * assistant keeps no package. The same object as long as the package and the
 * choices stay the same.
 */
function useLoadedFigure(
  bridge: Bridge,
  assistantId: string,
): LoadedFigure | null {
  const [shown, setShown] = useState<LoadedFigure | null>(
    loaded?.assistantId === assistantId ? loaded : null,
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
    setShown(loaded?.assistantId === assistantId ? loaded : null);
    if (assistantId === "") return;
    let stopped = false;
    bridge
      .request("device_copy.figure_package_read", { assistant_id: assistantId })
      .then((answer) => {
        const { figure, package_base64 } = answer.body as DeviceFigurePackage;
        if (stopped) return;
        // The assistant keeps no package now: drop the one shown before.
        if (figure === undefined || package_base64 === undefined) {
          if (loaded?.assistantId === assistantId) {
            URL.revokeObjectURL(loaded.url);
            loaded = null;
          }
          setShown(null);
          return;
        }
        // The same package as the one already loaded: keep its address. Other
        // choices then go on the figure that is drawn.
        if (
          loaded?.assistantId === assistantId &&
          loaded.figure.package_hash === figure.package_hash
        ) {
          if (!sameChoices(loaded.figure, figure))
            loaded = { ...loaded, figure };
          setShown(loaded);
          return;
        }
        const text = atob(package_base64);
        const bytes = new Uint8Array(text.length);
        for (let i = 0; i < text.length; i++) bytes[i] = text.charCodeAt(i);
        const made = URL.createObjectURL(
          new Blob([bytes], { type: "application/zip" }),
        );
        // A player reads its package when it starts, so the old address may go.
        if (loaded) URL.revokeObjectURL(loaded.url);
        loaded = { assistantId, figure, url: made };
        setShown(loaded);
      })
      .catch(() => {});
    return () => {
      stopped = true;
    };
  }, [bridge, assistantId, storedCount]);
  return shown;
}

/**
 * The assistant's figure, driven by the server: `voice.state` sets what it
 * is doing, `voice.closed` ends that, and `character.tag` plays the tags of
 * the reply. Its mouth follows the speech the device plays. Until its first
 * frame, and when it cannot be drawn, its still picture stands in; without a
 * package a soft shape. A figure that could not be drawn is
 * tried again when the browser gives the graphics back, and each time the page
 * or the screen is shown again.
 */
export function AssistantFigure({
  bridge,
  assistantId,
  shownReply,
  faceSize,
  wholeHeight,
  rest = "awake",
  seenCards,
}: {
  bridge: Bridge;
  assistantId: string;
  /** Draw only the face, in a circle of this many pixels (the folded call). */
  faceSize?: number;
  /** The height of the whole figure, as CSS. Left out: as the screens draw it. */
  wholeHeight?: string;
  /**
   * The newest assistant line of the transcript on the page, as committed:
   * its id and its length in characters (code points, as the server counts).
   * Missing while no transcript is shown.
   */
  shownReply?: { id: string; chars: number };
  /** How it rests on the idle screen: asleep at night, not drawn in the dark. */
  rest?: FigureRest;
  /** The figure looks for a moment at each card that comes into sight. */
  seenCards?: SeenCards;
}) {
  const shownFigure = useLoadedFigure(bridge, assistantId);
  const framing = faceSize === undefined ? "whole" : "face";
  const style =
    faceSize !== undefined
      ? { height: faceSize, width: faceSize }
      : wholeHeight !== undefined
        ? { ...figureSize, height: wholeHeight }
        : figureSize;
  const canvasRef = useRef<HTMLCanvasElement>(null);
  // Set when the figure cannot be drawn, until the next try.
  const [failed, setFailed] = useState(false);
  // Each try and each package has a canvas of its own: a canvas keeps its lost
  // context.
  const [attempt, setAttempt] = useState(0);
  const canvasKey = `${shownFigure?.url} ${attempt}`;
  // The canvas that has its figure on it. Over any other lies the still picture.
  const [drawnKey, setDrawnKey] = useState<string | null>(null);
  const cameAfterShape = useRef(shownFigure === null).current;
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

  const playerRef = useRef<DrivePlayer | null>(null);
  const restRef = useRef(rest);
  useEffect(() => {
    restRef.current = rest;
    playerRef.current?.setRest(rest);
  }, [rest]);

  // The page or the screen is shown again: try again.
  const screenDark = rest === "hidden";
  const wasDarkRef = useRef(screenDark);
  useEffect(() => {
    const wasDark = wasDarkRef.current;
    wasDarkRef.current = screenDark;
    if (!failed || screenDark) return;
    const tryAgain = () => setAttempt((count) => count + 1);
    if (wasDark) tryAgain();
    const onVisibility = () => {
      if (!document.hidden) tryAgain();
    };
    document.addEventListener("visibilitychange", onVisibility);
    return () => document.removeEventListener("visibilitychange", onVisibility);
  }, [failed, screenDark]);

  // A new choice of the same package, such as a colour, goes on the figure that
  // stands there. What it does goes on, also a flight.
  const shownFigureRef = useRef(shownFigure);
  useEffect(() => {
    shownFigureRef.current = shownFigure;
    if (shownFigure)
      playerRef.current?.setChoices(shownFigure.figure.choices).catch(() => {});
  }, [shownFigure]);

  const packageUrl = shownFigure?.url;
  useEffect(() => {
    const canvas = canvasRef.current;
    const shown = shownFigureRef.current;
    if (packageUrl === undefined || !shown || !canvas) return;
    const { figure, url } = shown;
    canvas.removeAttribute("data-figure-drawn");
    setFailed(false);
    let stopped = false;
    let player: DrivePlayer | null = null;
    const stops: (() => void)[] = [];
    const stopPlayer = () => {
      if (stopped) return;
      stopped = true;
      for (const stop of stops) stop();
      reportRef.current = null;
      playerRef.current = null;
      player?.dispose();
    };
    const showStill = () => {
      setDrawnKey(null);
      setFailed(true);
    };
    const startedAtMs = performance.now();
    let retryTimer: ReturnType<typeof setTimeout> | undefined;
    const onContextLost = (event: Event) => {
      // Without this the browser never gives the context back.
      event.preventDefault();
      stopPlayer();
      canvas.removeAttribute("data-figure-drawn");
      showStill();
    };
    const onContextRestored = () => {
      clearTimeout(retryTimer);
      retryTimer = setTimeout(
        () => setAttempt((count) => count + 1),
        Math.max(0, startedAtMs + RETRY_GAP_MS - performance.now()),
      );
    };
    canvas.addEventListener("webglcontextlost", onContextLost);
    canvas.addEventListener("webglcontextrestored", onContextRestored);
    // The mark is set by the player's render path, after a frame was drawn
    // without an error. The joined run reads it.
    const reference = {
      id: figure.figure_id,
      version: figure.figure_version,
      hash: figure.package_hash,
      options: figure.choices,
    };
    let speechRateHz = 0;
    // Its code is large (three.js), and is loaded with the first figure.
    import("@heem/figure-view")
      .then(({ createDrivePlayer, VOICE_SAMPLE_RATE_HZ }) => {
        speechRateHz = VOICE_SAMPLE_RATE_HZ;
        return createDrivePlayer(canvas, url, reference, { framing }, () => {
          if (stopped) return;
          canvas.setAttribute("data-figure-drawn", "true");
          // At once, so that the browser paints the frame and the picture's
          // going together.
          flushSync(() => setDrawnKey(canvasKey));
        });
      })
      .then((made) => {
        if (stopped) {
          made.dispose();
          return;
        }
        player = made;
        playerRef.current = made;
        // Another choice was made while it loaded.
        const latest = shownFigureRef.current?.figure;
        if (latest && !sameChoices(latest, figure))
          made.setChoices(latest.choices).catch(() => {});
        made.setRest(restRef.current);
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
          // Also what it does already: a figure is made when a conversation
          // starts, and loads for longer than the first state takes.
          followVoiceState(bridge, (body) => {
            made.setVoiceState(body);
            if (body.state !== "speaking") made.clearSpeechHeard();
          }),
          // The device plays the speech; each report of how much was heard is
          // the audio clock the figure's tags fire by.
          bridge.on("voice.played", (body) =>
            body.playback_stopped
              ? made.reportPlaybackStopped(body.samples_played)
              : made.reportSpeechHeard(body.samples_played, speechRateHz),
          ),
          // How loud that speech is, for the mouth.
          bridge.on("voice.speech_loudness", (body) =>
            made.reportSpeechLoudness(body.from_sample, body.loudness),
          ),
          bridge.on("character.tag", (body) => made.addTagEvent(body)),
        );
        if (seenCards) {
          stops.push(
            seenCards.listen((card) => {
              const { right, up } = whereFrom(
                canvas.getBoundingClientRect(),
                card.getBoundingClientRect(),
              );
              made.lookAtCard(right, up);
            }),
          );
        }
      })
      .catch(() => {
        if (!stopped) showStill();
      });
    return () => {
      stopPlayer();
      clearTimeout(retryTimer);
      canvas.removeEventListener("webglcontextlost", onContextLost);
      canvas.removeEventListener("webglcontextrestored", onContextRestored);
    };
  }, [bridge, packageUrl, framing, seenCards, canvasKey]);

  if (!shownFigure) return <FigureFallback style={style} />;
  const drawn = drawnKey === canvasKey;
  // The picture comes first: out of the layout, it then stands where the canvas
  // does, in any box.
  return (
    <>
      {!drawn && (
        <StillFigure
          shown={shownFigure}
          face={framing === "face"}
          style={style}
          afterShape={cameAfterShape}
        />
      )}
      <canvas
        key={canvasKey}
        ref={canvasRef}
        className={
          framing === "face" ? "rounded-full bg-accent-soft" : undefined
        }
        style={drawn ? style : { ...style, visibility: "hidden" }}
        // The assistant and the package the canvas draws, for the joined run
        // to read.
        data-assistant-id={assistantId}
        data-figure-package={shownFigure.url}
      />
    </>
  );
}
