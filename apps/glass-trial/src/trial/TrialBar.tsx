import { useEffect, useState } from "react";
import {
  type FigureState,
  figureSpeak,
  setFigureState,
  useFigureStatus,
} from "../figure/figure";
import { readHud, webglRenderer } from "./hud";
import type { TypeResult } from "./typeTest";

const FIGURE_STATES: [FigureState, string, string][] = [
  ["idle", "Alt 1", "Idle"],
  ["listening", "Alt 2", "Listening"],
  ["thinking", "Alt 3", "Thinking"],
];

/** How the glass is drawn. */
export type Way = "css" | "canvas";
/** What is shown: the launcher, or the "glass over the figure" test page. */
export type Scene = "launcher" | "figure";
export type Level = "clear" | "thick" | "solid";
export type Scheme = "light" | "dark";
/** Look of the launcher's panel: its own thick tint, or the thin one. */
export type Look = "launcher" | "thin";

export interface TrialState {
  way: Way;
  scene: Scene;
  talk: boolean;
  scheme: Scheme;
  level: Level;
  /** Background "See-through": no backdrop of our own, the desktop shows. */
  seeThrough: boolean;
  /** The window was started with --opaque: it cannot be see-through. */
  opaque: boolean;
  look: Look;
  hud: boolean;
  /** A small draggable glass menu over the figure (launcher, in both ways). */
  overFigure: boolean;
  /** Test: the draggable panel or menu moves by itself. */
  move: boolean;
  /** Test: a series of queries is being typed into the search field. */
  typing: boolean;
  /** The last type test of each way. */
  typeResult: Partial<Record<Way, TypeResult>>;
}

const WAYS: [Way, string, string][] = [
  ["css", "F1", "CSS"],
  ["canvas", "F2", "Canvas"],
];
const SCENES: [Scene, string][] = [
  ["launcher", "Launcher"],
  ["figure", "Over the figure"],
];

function Hud() {
  const [h, setH] = useState(readHud);
  useEffect(() => {
    const id = window.setInterval(() => setH(readHud()), 500);
    return () => window.clearInterval(id);
  }, []);
  const ms = (n: number) => (n ? n.toFixed(1) : "-");
  return (
    <span className="hud">
      page {h.fps.toFixed(0)} fps (p95 {ms(h.frameP95)} ms)
      {h.canvasFps !== null && (
        <>
          {" "}
          · canvas {h.canvasFps.toFixed(0)} draws/s, draw CPU {ms(h.canvasMs)}{" "}
          ms (p95 {ms(h.canvasP95)})
        </>
      )}{" "}
      · key→results {ms(h.keyLast)}/{ms(h.keyP95)} ms · first paint{" "}
      {ms(h.firstPaintMs)} ms · WebKit {h.webkit}
    </span>
  );
}

/** Move on the launcher needs the F9 menu over the figure (talk layout). */
export function toggleMove(s: TrialState): Partial<TrialState> {
  return !s.move && s.scene === "launcher"
    ? { move: true, overFigure: true, talk: true }
    : { move: !s.move };
}

/** The numbers of the type tests, until the next run. */
function TypeNumbers(props: { s: TrialState }) {
  const { typing, typeResult } = props.s;
  const f = (n: number) => n.toFixed(1);
  const parts = WAYS.map(([w, , label]) => {
    const r = typeResult[w];
    if (!r) return null;
    return r.complete
      ? `${label}: median ${f(r.median)} ms, p95 ${f(r.p95)} ms (${r.n} keys)`
      : `${label}: incomplete (${r.n}/${r.total})`;
  }).filter(Boolean);
  return (
    <span className="hud">
      Type test: {typing ? "running ... " : parts.length ? "" : "not run yet"}
      {parts.join(" · ")}
    </span>
  );
}

export function TrialBar(props: {
  state: TrialState;
  set: (patch: Partial<TrialState>) => void;
}) {
  const { state: s, set } = props;
  const fig = useFigureStatus();
  const toggle = (
    on: boolean,
    label: string,
    onClick: () => void,
    title?: string,
  ) => (
    <button
      type="button"
      className={`tog${on ? " on" : ""}`}
      onClick={onClick}
      title={title}
    >
      {label}
    </button>
  );
  const tab = (
    on: boolean,
    label: string,
    onClick: () => void,
    off = false,
  ) => (
    <button
      type="button"
      key={label}
      className={`tab${on ? " on" : ""}`}
      disabled={off}
      onClick={onClick}
    >
      {label}
    </button>
  );
  return (
    <div className="trial-bar" data-tauri-drag-region>
      <div className="bar-row" data-tauri-drag-region>
        <span className="tag">TRIAL</span>
        <span className="fig-label">Glass</span>
        {WAYS.map(([w, key, label]) =>
          tab(s.way === w, `${key} ${label}`, () => set({ way: w })),
        )}
        <span className="sep" />
        <span className="fig-label">Scene (F3)</span>
        {SCENES.map(([sc, label]) =>
          tab(s.scene === sc, label, () => set({ scene: sc })),
        )}
        <span className="sep" />
        <span
          className="fig-label"
          title={s.opaque ? "started with --opaque" : undefined}
        >
          Background (F7)
        </span>
        {tab(!s.seeThrough, "Ours", () => set({ seeThrough: false }))}
        {tab(
          s.seeThrough && !s.opaque,
          "See-through",
          () => set({ seeThrough: true }),
          s.opaque,
        )}
        {s.opaque && <span className="fig-status">started with --opaque</span>}
      </div>
      <div className="bar-row" data-tauri-drag-region>
        <span className="fig-label">Look (Alt L)</span>
        {tab(s.look === "launcher", "Launcher", () =>
          set({ look: "launcher" }),
        )}
        {tab(s.look === "thin", "Thin", () => set({ look: "thin" }))}
        <span className="sep" />
        {toggle(s.talk, "F4 Talk", () => set({ talk: !s.talk }))}
        {toggle(s.scheme === "dark", `F5 ${s.scheme}`, () =>
          set({ scheme: s.scheme === "dark" ? "light" : "dark" }),
        )}
        <button
          type="button"
          className="tog"
          onClick={() =>
            set({
              level:
                s.level === "clear"
                  ? "thick"
                  : s.level === "thick"
                    ? "solid"
                    : "clear",
            })
          }
        >
          F6 glass: {s.level}
        </button>
        {toggle(s.overFigure, "F9 Menu", () =>
          set({ overFigure: !s.overFigure }),
        )}
        {toggle(s.hud, "F8 HUD", () => set({ hud: !s.hud }))}
        <span className="sep" />
        <span className="fig-label">Tests</span>
        {toggle(
          s.move,
          "Alt M Move",
          () => set(toggleMove(s)),
          "The panel (test page) or the F9 menu moves by itself",
        )}
        {toggle(
          s.typing,
          "Alt T Type test",
          () => set({ typing: !s.typing, scene: "launcher" }),
          "Types 30 keys into the search field, then shows median and p95",
        )}
      </div>
      <div className="bar-row" data-tauri-drag-region>
        <span className="fig-label">Figure</span>
        {FIGURE_STATES.map(([st, key, label]) => (
          <button
            type="button"
            key={st}
            className={`tog${fig.state === st ? " on" : ""}`}
            onClick={() => setFigureState(st)}
          >
            {key} {label}
          </button>
        ))}
        <button
          type="button"
          className={`tog${fig.speaking ? " on" : ""}`}
          onClick={figureSpeak}
        >
          Alt S Speak
        </button>
        {fig.phase !== "ready" && (
          <span className="fig-status">{fig.phase}</span>
        )}
        <span className="sp" />
        <span className="hud" title="The renderer WebGL reports">
          WebGL: {webglRenderer()}
        </span>
      </div>
      {s.hud && (
        <div className="hud-row">
          <Hud />
        </div>
      )}
      {s.hud && (
        <div className="hud-row">
          <TypeNumbers s={s} />
        </div>
      )}
    </div>
  );
}
