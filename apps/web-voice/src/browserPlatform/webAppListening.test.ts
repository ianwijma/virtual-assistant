import type { Bridge } from "@heem/bridge";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import {
  createWebAppListening,
  READ_AGAIN_MS,
  READ_WAIT_MS,
  SAVE_AGAIN_MS,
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

test("off stays off when it is not kept, and is saved again", async () => {
  // Also after a quick on and off, over a stored off and over a stored on.
  for (const isStoredOn of [false, true]) {
    const { request, sound, listening } = setUp();
    request.mockReturnValue(kept(isStoredOn));
    listening.subscribe(() => {});
    await vi.advanceTimersByTimeAsync(0);
    request.mockRejectedValue(new Error("full"));
    const on = listening.choose(true).catch(() => "failed");
    const off = listening.choose(false).catch(() => "failed");
    expect(await Promise.all([on, off])).toEqual(["failed", "failed"]);
    expect(listening.isOn()).toBe(false);
    expect(sound.setWakeWord).toHaveBeenLastCalledWith(false, true);

    request.mockReturnValue(kept(false));
    request.mockClear();
    await vi.advanceTimersByTimeAsync(SAVE_AGAIN_MS);
    expect(request).toHaveBeenCalledExactlyOnceWith(
      "device_copy.web_app_listening_choose",
      { while_page_in_view: false },
    );
    await vi.advanceTimersByTimeAsync(2 * SAVE_AGAIN_MS);
    expect(request).toHaveBeenCalledTimes(1);
  }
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
