import { useEffect, useState } from "react";
import {
  type FigureState,
  figureSpeak,
  setFigureState,
  useFigureStatus,
} from "../figure/figure";
import { readHud, webglRenderer } from "./hud";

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

export interface TrialState {
  way: Way;
  scene: Scene;
  talk: boolean;
  scheme: Scheme;
  level: Level;
  seeThrough: boolean;
  hud: boolean;
  /** A small draggable glass menu over the figure (launcher, in both ways). */
  overFigure: boolean;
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

export function TrialBar(props: {
  state: TrialState;
  set: (patch: Partial<TrialState>) => void;
}) {
  const { state: s, set } = props;
  const fig = useFigureStatus();
  const toggle = (on: boolean, label: string, onClick: () => void) => (
    <button type="button" className={`tog${on ? " on" : ""}`} onClick={onClick}>
      {label}
    </button>
  );
  return (
    <div className="trial-bar" data-tauri-drag-region>
      <div className="bar-row" data-tauri-drag-region>
        <span className="tag">TRIAL</span>
        <span className="fig-label">Glass</span>
        {WAYS.map(([w, key, label]) => (
          <button
            type="button"
            key={w}
            className={`tab${s.way === w ? " on" : ""}`}
            onClick={() => set({ way: w })}
          >
            {key} {label}
          </button>
        ))}
        <span className="sep" />
        <span className="fig-label">Scene (F3)</span>
        {SCENES.map(([sc, label]) => (
          <button
            type="button"
            key={sc}
            className={`tab${s.scene === sc ? " on" : ""}`}
            onClick={() => set({ scene: sc })}
          >
            {label}
          </button>
        ))}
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
        {toggle(s.seeThrough, "F7 see-through", () =>
          set({ seeThrough: !s.seeThrough }),
        )}
        {toggle(s.hud, "F8 HUD", () => set({ hud: !s.hud }))}
        {toggle(s.overFigure, "F9 Menu", () =>
          set({ overFigure: !s.overFigure }),
        )}
      </div>
      <div className="bar-row bar-row-2" data-tauri-drag-region>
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
    </div>
  );
}
