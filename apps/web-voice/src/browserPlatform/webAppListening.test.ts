// @vitest-environment jsdom

import type { Bridge } from "@heem/bridge";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import {
  ANSWER_WAIT_MS,
  createWebAppListening,
  SLOW_SAVE_MS,
  TRY_AGAIN_MS,
} from "./webAppListening";

beforeEach(() => {
  vi.useFakeTimers();
  vi.spyOn(console, "warn").mockImplementation(() => {});
});
afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
  localStorage.clear();
});

const kept = (isOn: boolean) =>
  Promise.resolve({
    type: "device_copy.web_app_listening",
    body: { while_page_in_view: isOn },
  });
const hangs = () => new Promise(() => {});

function setUp() {
  const request = vi.fn();
  const sound = { setWakeWord: vi.fn(), takeTouch: vi.fn() };
  const bridge = { request } as unknown as Bridge;
  return { request, sound, listening: createWebAppListening(bridge, sound) };
}

test("a read that hangs is told, and read again until it answers", async () => {
  const { request, sound, listening } = setUp();
  request.mockImplementation(hangs);
  listening.subscribe(() => {});
  await vi.advanceTimersByTimeAsync(ANSWER_WAIT_MS);
  expect(listening.isUnread()).toBe(true);
  expect(listening.isOn()).toBeUndefined();

  // Also after a touch whose read hangs.
  listening.readAtTouch();
  await vi.advanceTimersByTimeAsync(ANSWER_WAIT_MS);
  expect(listening.isUnread()).toBe(true);
  expect(sound.setWakeWord).not.toHaveBeenCalledWith(true, expect.anything());

  request.mockImplementation(() => kept(true));
  await vi.advanceTimersByTimeAsync(TRY_AGAIN_MS);
  expect(listening.isUnread()).toBe(false);
  expect(listening.isOn()).toBe(true);
  expect(sound.setWakeWord).toHaveBeenLastCalledWith(true, false);
});

test("what was chosen last holds, is saved last, and until it is kept", async () => {
  const { request, sound, listening } = setUp();
  request.mockImplementation(() => kept(true));
  listening.subscribe(() => {});
  await vi.advanceTimersByTimeAsync(0);

  // The first save hangs while the person changes their mind twice.
  request.mockReset();
  request.mockImplementationOnce(hangs);
  request.mockRejectedValueOnce(new Error("full"));
  request.mockImplementation((_, { while_page_in_view }) =>
    kept(while_page_in_view),
  );
  const saved = () => request.mock.calls.map(([, body]) => body);
  listening.choose(true);
  listening.choose(false);
  expect(saved()).toEqual([{ while_page_in_view: true }]);
  expect(listening.isNotKept()).toBe(false);
  await vi.advanceTimersByTimeAsync(SLOW_SAVE_MS);
  expect(listening.isNotKept()).toBe(true);

  await vi.advanceTimersByTimeAsync(ANSWER_WAIT_MS);
  expect(listening.isNotKept()).toBe(true);
  expect(listening.isOn()).toBe(false);
  await vi.advanceTimersByTimeAsync(TRY_AGAIN_MS);
  expect(listening.isNotKept()).toBe(false);
  expect(saved()).toEqual([
    { while_page_in_view: true },
    { while_page_in_view: false },
    { while_page_in_view: false },
  ]);
  expect(sound.setWakeWord).toHaveBeenLastCalledWith(false, true);
  await vi.advanceTimersByTimeAsync(10 * TRY_AGAIN_MS);
  expect(request).toHaveBeenCalledTimes(3);
});

test("a page that begins before off was kept is off too, and saves it", async () => {
  const before = setUp();
  before.request.mockImplementation(hangs);
  before.listening.choose(true);
  before.listening.choose(false);

  const next = setUp();
  next.request.mockImplementation(() => kept(false));
  next.listening.subscribe(() => {});
  await vi.advanceTimersByTimeAsync(0);
  expect(next.listening.isOn()).toBe(false);
  expect(next.request.mock.calls).toEqual([
    ["device_copy.web_app_listening_choose", { while_page_in_view: false }],
  ]);
  expect(next.sound.setWakeWord).not.toHaveBeenCalledWith(
    true,
    expect.anything(),
  );

  // Kept: from now on the copy says what holds.
  const last = setUp();
  last.request.mockImplementation(() => kept(true));
  last.listening.subscribe(() => {});
  await vi.advanceTimersByTimeAsync(0);
  expect(last.listening.isOn()).toBe(true);
});
