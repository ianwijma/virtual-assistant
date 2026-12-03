import { type Bridge, referenceConversation, type Step } from "@heem/bridge";
import { createMockBridge } from "@heem/bridge/mock";
import { createTauriBridge } from "@heem/bridge/tauri";

// The device messages the page sends. The core sends every other one itself
// (session.hello, sync.*, health.ping), so they are left out of the replay.
export const UI_TYPES = [
  "signin.email",
  "signin.code",
  "signin.register",
  "voice.typed",
];

/** The reference conversation without the device steps the page never sends. */
export function replaySteps(steps: Step[]): Step[] {
  return steps.filter(
    (step) => step.step !== "device" || UI_TYPES.includes(step.envelope.type),
  );
}

/** The Tauri bridge inside the app, the replayed conversation in a browser. */
export function openBridge(): Bridge {
  if ("__TAURI_INTERNALS__" in window) return createTauriBridge();
  return createMockBridge({ steps: replaySteps(referenceConversation) });
}
