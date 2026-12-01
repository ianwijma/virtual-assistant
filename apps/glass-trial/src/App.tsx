import { HeemIconProvider } from "@heem/assets/icons";
import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState } from "react";
import { TrialBar, type TrialState } from "./trial/TrialBar";
import { CanvasGlassView } from "./views/CanvasGlassView";
import { CssGlassView } from "./views/CssGlassView";
import { FigureGlassView } from "./views/FigureGlassView";

const systemDark = () =>
  window.matchMedia("(prefers-color-scheme: dark)").matches;

export function App() {
  const [s, setS] = useState<TrialState>(() => ({
    view: "css",
    talk: false,
    scheme: systemDark() ? "dark" : "light",
    level: "clear",
    seeThrough: false,
    hud: true,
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
      const patch: Record<string, Partial<TrialState> | undefined> = {
        F1: { view: "css" },
        F2: { view: "canvas" },
        F3: { view: "figure" },
      };
      let p = patch[e.key];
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
      if (!p) return;
      e.preventDefault();
      set(p);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [s, set]);

  const view = { talk: s.talk, seeThrough: s.seeThrough };
  return (
    <HeemIconProvider small>
      <div className="app">
        {s.view === "css" && <CssGlassView {...view} />}
        {s.view === "canvas" && <CanvasGlassView {...view} />}
        {s.view === "figure" && <FigureGlassView {...view} />}
        <TrialBar state={s} set={set} />
      </div>
    </HeemIconProvider>
  );
}
