import { expect, test } from "vitest";
import { stateOfTalking } from "./stateOfTalking";

const both = { microphoneMissing: true, speakerMissing: true };
const heard = { muted: false, listens: true };

test("What does not work is shown in place of what it stops", () => {
  expect(stateOfTalking("listening", heard)).toBe("listening");
  expect(stateOfTalking("listening", heard, both)).toBe("no_microphone");
  expect(stateOfTalking("speaking", heard, both)).toBe("no_speaker");
  // It still thinks about what it heard before.
  expect(stateOfTalking("thinking", heard, both)).toBe("thinking");
  // The person muted it themselves.
  const muted = { muted: true, listens: true };
  expect(stateOfTalking("listening", muted, both)).toBe("muted");
  // Always listening is on and the wake word would do nothing.
  const rests = { muted: false, listens: false };
  expect(stateOfTalking("idle", rests, both)).toBe("no_microphone");
  expect(stateOfTalking("idle", rests)).toBe("ready");
});
