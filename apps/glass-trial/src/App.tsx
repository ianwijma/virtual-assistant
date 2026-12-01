import { HeemIconProvider } from "@heem/assets/icons";
import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState } from "react";
import { figureSpeak, loadFigure, setFigureState } from "./figure/figure";
import { setHudView } from "./trial/hud";
import { TrialBar, type TrialState } from "./trial/TrialBar";
import { FigureGlassView } from "./views/FigureGlassView";
import { LauncherView } from "./views/LauncherView";

const systemDark = () =>
  window.matchMedia("(prefers-color-scheme: dark)").matches;

export function App() {
  const [s, setS] = useState<TrialState>(() => ({
    way: "css",
    scene: "launcher",
    talk: false,
    scheme: systemDark() ? "dark" : "light",
    level: "clear",
    seeThrough: false,
    hud: true,
    overFigure: false,
  }));
  const set = useCallback(
    (patch: Partial<TrialState>) => setS((old) => ({ ...old, ...patch })),
    [],
  );

  // The window was started with --opaque: give it a ground.
  useEffect(() => {
    invoke<{ opaque: boolean }>("trial_info")
      .then((i) =>
        document.documentElement.classList.toggle("opaque", i.opaque),
      )
      .catch(() => document.documentElement.classList.add("opaque"));
  }, []);

  // Load the figure at start, so that a view has it at once.
  useEffect(() => {
    loadFigure().catch(() => {});
  }, []);

  // Each way of drawing has its own timing samples, which start empty,
  // also when the scene changes.
  useEffect(() => {
    setHudView(s.way);
  }, [s.way, s.scene]);

  // The classes of the tokens go on <html>.
  useEffect(() => {
    const c = document.documentElement.classList;
    c.add("compact");
    c.toggle("light", s.scheme === "light");
    c.toggle("dark", s.scheme === "dark");
    for (const l of ["clear", "thick", "solid"])
      c.toggle(`level-${l}`, s.level === l);
    c.toggle("see-through", s.seeThrough);
  }, [s.scheme, s.level, s.seeThrough]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.altKey && !e.ctrlKey && !e.metaKey) {
        const fig: Record<string, () => void> = {
          Digit1: () => setFigureState("idle"),
          Digit2: () => setFigureState("listening"),
          Digit3: () => setFigureState("thinking"),
          KeyS: figureSpeak,
        };
        const act = fig[e.code];
        if (act) {
          e.preventDefault();
          act();
          return;
        }
      }
      const patch: Record<string, Partial<TrialState> | undefined> = {
        F1: { way: "css" },
        F2: { way: "canvas" },
      };
      let p = patch[e.key];
      if (e.key === "F3")
        p = { scene: s.scene === "figure" ? "launcher" : "figure" };
      if (e.key === "F4") p = { talk: !s.talk };
      if (e.key === "F5")
        p = { scheme: s.scheme === "dark" ? "light" : "dark" };
      if (e.key === "F6")
        p = {
          level: { clear: "thick", thick: "solid", solid: "clear" }[
            s.level
          ] as TrialState["level"],
        };
      if (e.key === "F7") p = { seeThrough: !s.seeThrough };
      if (e.key === "F8") p = { hud: !s.hud };
      if (e.key === "F9") p = { overFigure: !s.overFigure };
      if (!p) return;
      e.preventDefault();
      set(p);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [s, set]);

  const view = {
    talk: s.talk,
    seeThrough: s.seeThrough,
    dark: s.scheme === "dark",
  };
  return (
    <HeemIconProvider small>
      <div className="app">
        {s.scene === "figure" ? (
          <FigureGlassView {...view} canvas={s.way === "canvas"} />
        ) : (
          <LauncherView
            {...view}
            canvas={s.way === "canvas"}
            overFigure={s.overFigure}
          />
        )}
        <TrialBar state={s} set={set} />
      </div>
    </HeemIconProvider>
  );
}
