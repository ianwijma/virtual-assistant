import type { Bridge } from "@heem/bridge";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import {
  createWebAppListening,
  READ_AGAIN_MS,
  READ_WAIT_MS,
} from "./webAppListening";

beforeEach(() => {
  vi.useFakeTimers();
  vi.spyOn(console, "warn").mockImplementation(() => {});
});
afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

const kept = (isOn: boolean) =>
  Promise.resolve({
    type: "device_copy.web_app_listening",
    body: { while_page_in_view: isOn },
  });

function setUp() {
  const request = vi.fn();
  const sound = { setWakeWord: vi.fn(), takeTouch: vi.fn() };
  const bridge = { request } as unknown as Bridge;
  return { request, sound, listening: createWebAppListening(bridge, sound) };
}

test("a read that hangs is told, and read again until it answers", async () => {
  const { request, sound, listening } = setUp();
  request.mockReturnValue(new Promise(() => {}));
  listening.subscribe(() => {});
  await vi.advanceTimersByTimeAsync(READ_WAIT_MS);
  expect(listening.isUnread()).toBe(true);
  expect(listening.isOn()).toBeUndefined();

  // Also after a touch whose read hangs.
  listening.readAtTouch();
  await vi.advanceTimersByTimeAsync(READ_WAIT_MS);
  expect(listening.isUnread()).toBe(true);
  expect(sound.setWakeWord).not.toHaveBeenCalledWith(true, expect.anything());

  request.mockReturnValue(kept(true));
  await vi.advanceTimersByTimeAsync(READ_AGAIN_MS);
  expect(listening.isUnread()).toBe(false);
  expect(listening.isOn()).toBe(true);
  expect(sound.setWakeWord).toHaveBeenLastCalledWith(true, false);
});

test("a choice that is not kept leaves a switch that was not read unknown", async () => {
  const { request, listening } = setUp();
  request.mockRejectedValue(new Error("unreadable"));
  listening.subscribe(() => {});
  await vi.advanceTimersByTimeAsync(0);
  await expect(listening.choose(true)).rejects.toThrow();
  expect(listening.isOn()).toBeUndefined();

  request.mockReturnValue(kept(false));
  await vi.advanceTimersByTimeAsync(READ_AGAIN_MS);
  expect(listening.isOn()).toBe(false);
});
