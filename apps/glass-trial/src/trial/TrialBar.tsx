import { useEffect, useState } from "react";
import { readHud } from "./hud";

export type View = "css" | "canvas" | "figure";
export type Level = "clear" | "thick" | "solid";
export type Scheme = "light" | "dark";

export interface TrialState {
  view: View;
  talk: boolean;
  scheme: Scheme;
  level: Level;
  seeThrough: boolean;
  hud: boolean;
}

const VIEWS: [View, string, string][] = [
  ["css", "F1", "CSS glass"],
  ["canvas", "F2", "Canvas glass"],
  ["figure", "F3", "Glass over the figure"],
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
      {h.fps.toFixed(0)} fps · frame p95 {ms(h.frameP95)} ms · key→paint{" "}
      {ms(h.keyLast)}/{ms(h.keyP95)} ms · first paint {ms(h.firstPaintMs)} ms (
      {h.firstPaintFrom}) · WebKit {h.webkit}
    </span>
  );
}

export function TrialBar(props: {
  state: TrialState;
  set: (patch: Partial<TrialState>) => void;
}) {
  const { state: s, set } = props;
  const toggle = (on: boolean, label: string, onClick: () => void) => (
    <button type="button" className={`tog${on ? " on" : ""}`} onClick={onClick}>
      {label}
    </button>
  );
  return (
    <div className="trial-bar" data-tauri-drag-region>
      <div className="bar-row" data-tauri-drag-region>
        <span className="tag">TRIAL</span>
        {VIEWS.map(([v, key, label]) => (
          <button
            type="button"
            key={v}
            className={`tab${s.view === v ? " on" : ""}`}
            onClick={() => set({ view: v })}
          >
            {key} {label}
          </button>
        ))}
        <span className="sep" />
        {toggle(s.talk, "F4 Talk layout", () => set({ talk: !s.talk }))}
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
      </div>
      {s.hud && (
        <div className="hud-row">
          <Hud />
        </div>
      )}
    </div>
  );
}
