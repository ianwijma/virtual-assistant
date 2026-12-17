import { onBackButtonPress } from "@tauri-apps/api/app";
import { useEffect, useRef } from "react";
import type { BackStep } from "./backStep";

/**
 * Take over Android's back button while there is something to go back to.
 * At "leave-app" no listener is registered, so the system's own back runs and
 * leaves the app. `run` is called with the step that was current when back was
 * pressed.
 */
export function useBackButton(
  step: BackStep,
  run: (step: Exclude<BackStep, "leave-app">) => void,
): void {
  const runRef = useRef(run);
  runRef.current = run;

  useEffect(() => {
    if (step === "leave-app") return;
    let live = true;
    let unregister: (() => Promise<void>) | undefined;
    onBackButtonPress(() => runRef.current(step))
      .then((listener) => {
        if (live) unregister = () => listener.unregister();
        else void listener.unregister();
      })
      .catch(() => {});
    return () => {
      live = false;
      void unregister?.();
    };
  }, [step]);
}
