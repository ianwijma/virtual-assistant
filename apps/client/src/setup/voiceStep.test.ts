import type { Bridge, EnrolmentState } from "@heem/bridge";
import { expect, test } from "vitest";
import { readVoiceState, showsVoiceStep } from "./voiceStep";

// A bridge whose copy has no state until `arrive` is called.
function fakeBridge() {
  let state: EnrolmentState | undefined;
  let changed: (() => void) | undefined;
  const bridge = {
    request: async () => ({
      type: "device_copy.enrolment",
      body: { state },
    }),
    on: (_type: string, handler: () => void) => {
      changed = handler;
      return () => {
        changed = undefined;
      };
    },
  } as unknown as Bridge;
  return {
    bridge,
    arrive: (next: EnrolmentState) => {
      state = next;
      changed?.();
    },
  };
}

test("the state that arrives after the first read is waited for", async () => {
  const { bridge, arrive } = fakeBridge();
  const read = readVoiceState(bridge, 1000);
  await new Promise((resolve) => setTimeout(resolve, 10));
  arrive(none);
  expect(await read).toEqual(none);
});

test("no state by the limit gives undefined", async () => {
  const { bridge } = fakeBridge();
  expect(await readVoiceState(bridge, 20)).toBeUndefined();
});

const none: EnrolmentState = { parts: [] };
const recorded: EnrolmentState = { parts: [], recorded_since: 1 };

test("the voice step shows for a personal device with no voice yet", () => {
  expect(showsVoiceStep("personal", none)).toBe(true);
});

test("the voice step is left out for a household device, a known voice or an unknown state", () => {
  expect(showsVoiceStep("household", none)).toBe(false);
  expect(showsVoiceStep("personal", recorded)).toBe(false);
  expect(showsVoiceStep("personal", undefined)).toBe(false);
});
