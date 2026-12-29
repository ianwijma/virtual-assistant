import { useEffect, useRef } from "react";
import { usePlatform } from "../platform/PlatformProvider";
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
  const { onBackButton } = usePlatform();
  const runRef = useRef(run);
  runRef.current = run;

  useEffect(() => {
    if (step === "leave-app") return;
    return onBackButton?.(() => runRef.current(step));
  }, [step, onBackButton]);
}
