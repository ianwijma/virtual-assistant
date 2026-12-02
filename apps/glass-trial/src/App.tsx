import { HeemIconProvider } from "@heem/assets/icons";
import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState } from "react";
import { figureSpeak, loadFigure, setFigureState } from "./figure/figure";
import { setHudView } from "./trial/hud";
import { TrialBar, type TrialState, toggleMove } from "./trial/TrialBar";
import { runTypeTest } from "./trial/typeTest";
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
    opaque: false,
    look: "launcher",
    hud: true,
    overFigure: false,
    move: false,
    typing: false,
    typeResult: {},
  }));
  const set = useCallback(
    (patch: Partial<TrialState>) => setS((old) => ({ ...old, ...patch })),
    [],
  );
  // A hook for the screenshots of the debug build (GLASS_TRIAL_EVAL).
  useEffect(() => {
    (window as unknown as { __trialSet?: typeof set }).__trialSet = set;
  }, [set]);

  // The window was started with --opaque: give it a ground, and no
  // see-through (nothing shows through it).
  useEffect(() => {
    const opaque = (o: boolean) => {
      document.documentElement.classList.toggle("opaque", o);
      set({ opaque: o, ...(o ? { seeThrough: false } : {}) });
    };
    invoke<{ opaque: boolean }>("trial_info")
      .then((i) => opaque(i.opaque))
      .catch(() => opaque(true));
  }, [set]);

  // The type test: starts on the launcher; a change of way or scene while it
  // runs starts it again (or stops it, off the launcher).
  useEffect(() => {
    if (!s.typing) return;
    if (s.scene !== "launcher") {
      set({ typing: false });
      return;
    }
    const way = s.way;
    return runTypeTest((r) =>
      setS((old) => ({
        ...old,
        typing: false,
        typeResult: r ? { ...old.typeResult, [way]: r } : old.typeResult,
      })),
    );
  }, [s.typing, s.way, s.scene, set]);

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
    c.toggle("look-thin", s.look === "thin");
  }, [s.scheme, s.level, s.seeThrough, s.look]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.altKey && !e.ctrlKey && !e.metaKey) {
        const fig: Record<string, () => void> = {
          Digit1: () => setFigureState("idle"),
          Digit2: () => setFigureState("listening"),
          Digit3: () => setFigureState("thinking"),
          KeyS: figureSpeak,
          KeyL: () => set({ look: s.look === "thin" ? "launcher" : "thin" }),
          KeyM: () => set(toggleMove(s)),
          KeyT: () => set({ typing: !s.typing, scene: "launcher" }),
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
      if (e.key === "F7" && !s.opaque) p = { seeThrough: !s.seeThrough };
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
    move: s.move,
  };
  return (
    <HeemIconProvider small>
      <div className="app">
        <TrialBar state={s} set={set} />
        <div className="scene">
          {s.scene === "figure" ? (
            <FigureGlassView {...view} canvas={s.way === "canvas"} />
          ) : (
            <LauncherView
              {...view}
              canvas={s.way === "canvas"}
              overFigure={s.overFigure}
            />
          )}
        </div>
      </div>
    </HeemIconProvider>
  );
}
