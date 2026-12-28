// @vitest-environment jsdom

import { HeemIconProvider } from "@heem/assets/icons";
import type { AudioFrame } from "@heem/bridge";
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeAll, expect, test } from "vitest";
import { createFakeSpeechApi } from "./api";
import { framesOf, type Microphone } from "./microphone";
import { SpeechPage } from "./SpeechPage";

afterEach(cleanup);

// jsdom has no matchMedia or ResizeObserver; the components ask for them.
beforeAll(() => {
  window.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
  window.matchMedia = (query: string) =>
    ({
      matches: false,
      media: query,
      addEventListener: () => {},
      removeEventListener: () => {},
    }) as unknown as MediaQueryList;
});

const SAID: AudioFrame[] = [{ samples: [1, 2, 3] }];

/** Hears until it is stopped. */
const untilStopped: Microphone = (stop) =>
  new Promise((resolve) => {
    stop.addEventListener("abort", () => resolve(SAID));
  });

async function openPage(microphone: Microphone) {
  const speechApi = createFakeSpeechApi();
  const heard: AudioFrame[][] = [];
  const testSpeechToText = speechApi.testSpeechToText;
  speechApi.testSpeechToText = (frames) => {
    heard.push(frames);
    return testSpeechToText(frames);
  };
  render(
    <HeemIconProvider>
      <SpeechPage speechApi={speechApi} microphone={microphone} />
    </HeemIconProvider>,
  );
  const tests = await screen.findAllByRole("button", { name: "Test" });
  return { heard, tests };
}

test("the speech to text test writes down what the admin says until Stop", async () => {
  const { heard, tests } = await openPage(untilStopped);
  await userEvent.click(tests[0] as HTMLElement);
  await screen.findByText("Listening. Say something.");
  expect(heard).toEqual([]);
  await userEvent.click(screen.getByRole("button", { name: "Stop" }));
  await screen.findByText("Heard: “What is the weather today?”");
  expect(heard).toEqual([SAID]);
});

test("the wake word test says how alike it was", async () => {
  const { tests } = await openPage(async () => SAID);
  // The fake scores 0.7, and the household needs 0.8.
  await userEvent.click(tests.at(-1) as HTMLElement);
  await screen.findByText(
    "Did not wake: “Hey Jeff”, 70% alike. Heard: “Hey, chef.”",
  );
});

test("a microphone that is not allowed says so", async () => {
  const { tests } = await openPage(async () => {
    throw new Error("The browser may not use the microphone.");
  });
  await userEvent.click(tests[0] as HTMLElement);
  await screen.findByText("The browser may not use the microphone.");
  expect(screen.queryByRole("button", { name: "Stop" })).toBeNull();
});

test("the sound is cut into whole frames", () => {
  const frames = framesOf(new Float32Array(330).fill(-2));
  expect(frames.map((frame) => frame.samples.length)).toEqual([320, 320]);
  expect(frames[1]?.samples.slice(9, 11)).toEqual([-32767, 0]);
});
