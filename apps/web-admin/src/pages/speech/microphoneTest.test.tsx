// @vitest-environment jsdom

import { HeemIconProvider } from "@heem/assets/icons";
import type { AudioFrame } from "@heem/bridge";
import { act, cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { createFakeSpeechApi } from "./api";
import { browserMicrophone, framesOf, type Microphone } from "./microphone";
import { SpeechPage } from "./SpeechPage";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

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

/** Hears until it is stopped; notes when it is left. */
function listeningMicrophone() {
  const seen = { left: false };
  const microphone: Microphone = ({ stop, leave }) =>
    new Promise((resolve, reject) => {
      stop.addEventListener("abort", () => resolve(SAID));
      leave.addEventListener("abort", () => {
        seen.left = true;
        reject(new Error("left"));
      });
    });
  return { microphone, seen };
}

async function openPage(microphone: Microphone) {
  const speechApi = createFakeSpeechApi();
  const heard: AudioFrame[][] = [];
  const losers: (() => void)[] = [];
  const testSpeechToText = speechApi.testSpeechToText;
  speechApi.testSpeechToText = (frames) => {
    heard.push(frames);
    return testSpeechToText(frames);
  };
  speechApi.onConnectionLost = (tell) => {
    losers.push(tell);
    return () => losers.splice(losers.indexOf(tell), 1);
  };
  const { unmount } = render(
    <HeemIconProvider>
      <SpeechPage speechApi={speechApi} microphone={microphone} />
    </HeemIconProvider>,
  );
  const tests = await screen.findAllByRole("button", { name: "Test" });
  const loseConnection = () =>
    act(() => {
      for (const tell of [...losers]) tell();
    });
  return { heard, tests, unmount, loseConnection };
}

test("the speech to text test writes down what the admin says until Stop", async () => {
  const { microphone } = listeningMicrophone();
  const { heard, tests } = await openPage(microphone);
  await userEvent.click(tests[0] as HTMLElement);
  await screen.findByText("Listening for 8 seconds at most. Say something.");
  expect(heard).toEqual([]);
  await userEvent.click(screen.getByRole("button", { name: "Stop" }));
  await screen.findByText("Heard: “What is the weather today?”");
  expect(heard).toEqual([SAID]);
});

test("leaving the page throws the recording away", async () => {
  const { microphone, seen } = listeningMicrophone();
  const { heard, tests, unmount } = await openPage(microphone);
  await userEvent.click(tests[0] as HTMLElement);
  await screen.findByText("Listening for 8 seconds at most. Say something.");
  unmount();
  await Promise.resolve();
  expect(seen.left).toBe(true);
  expect(heard).toEqual([]);
});

test("a lost connection ends the recording with a plain line", async () => {
  const { microphone, seen } = listeningMicrophone();
  const { heard, tests, loseConnection } = await openPage(microphone);
  await userEvent.click(tests[0] as HTMLElement);
  await screen.findByText("Listening for 8 seconds at most. Say something.");
  await loseConnection();
  await screen.findByText("The connection to the server was lost. Try again.");
  expect(screen.queryByRole("button", { name: "Stop" })).toBeNull();
  expect(seen.left).toBe(true);
  expect(heard).toEqual([]);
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

test("the browser's microphone closes at once when it is left", async () => {
  const track = { stop: vi.fn() };
  let opened: (stream: unknown) => void = () => {};
  vi.stubGlobal("navigator", {
    mediaDevices: {
      getUserMedia: () =>
        new Promise((resolve) => {
          opened = resolve;
        }),
    },
  });
  vi.stubGlobal(
    "MediaRecorder",
    class {
      state = "recording";
      start() {}
      // It never says that it ended.
      stop() {}
    },
  );
  const signals = { stop: new AbortController(), leave: new AbortController() };
  browserMicrophone({
    stop: signals.stop.signal,
    leave: signals.leave.signal,
  }).catch(() => {});
  opened({ getTracks: () => [track] });
  await new Promise((resolve) => setTimeout(resolve));
  expect(track.stop).not.toHaveBeenCalled();
  signals.leave.abort();
  expect(track.stop).toHaveBeenCalled();
});

test("the sound is cut into whole frames, 8 seconds at most", () => {
  const frames = framesOf(new Float32Array(330).fill(-2));
  expect(frames.map((frame) => frame.samples.length)).toEqual([320, 320]);
  expect(frames[1]?.samples.slice(9, 11)).toEqual([-32767, 0]);
  expect(framesOf(new Float32Array(9 * 16_000))).toHaveLength(400);
});
