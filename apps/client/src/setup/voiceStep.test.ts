import type { EnrolmentState } from "@heem/bridge";
import { expect, test } from "vitest";
import { showsVoiceStep } from "./voiceStep";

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
