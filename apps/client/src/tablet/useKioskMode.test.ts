// @vitest-environment jsdom
import type { Bridge } from "@heem/bridge";
import { act, cleanup, renderHook, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { READ_AGAIN_MS, useKioskMode } from "./useKioskMode";

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn(async () => {}) }));
vi.mock("@tauri-apps/api/core", () => ({ invoke }));

const hold = vi.fn();

beforeEach(() => {
  hold.mockClear();
  invoke.mockClear();
  window.HeemKiosk = { hold };
});
afterEach(() => {
  cleanup();
  window.HeemKiosk = undefined;
});

/** A device copy with a `kiosk_mode` that a test changes, as a sync does. */
function copyWith(first: boolean | undefined) {
  let value = first;
  let identityFails = false;
  let changed: (() => void) | undefined;
  const owner = { type: "device", device: "d1" };
  // Another household tablet's switch is in the copy too, always the opposite.
  const kitchen = {
    owner: { type: "device", device: "kitchen" },
    setting_key: "kiosk_mode",
    version: 9,
  };
  const bridge = {
    request: async (type: string) =>
      type === "device_copy.identity_read"
        ? identityFails
          ? { type: "device_copy.read_failed", body: {} }
          : { type: "device_copy.identity", body: { device_id: "d1" } }
        : {
            body: {
              settings: [
                { ...kitchen, value: value === false },
                ...(value === undefined
                  ? []
                  : [{ owner, setting_key: "kiosk_mode", value, version: 1 }]),
              ],
              waiting_changes: [],
            },
          },
    on: (_: string, listener: () => void) => {
      changed = listener;
      return () => {};
    },
  } as unknown as Bridge;
  const sync = async (next: boolean | undefined) => {
    value = next;
    await act(async () => changed?.());
  };
  const failIdentity = (fails: boolean) => {
    identityFails = fails;
  };
  return { bridge, sync, failIdentity };
}

test("a failed read of the device's id does not hold a tablet that is switched off", async () => {
  vi.useFakeTimers();
  vi.spyOn(console, "warn").mockImplementation(() => {});
  try {
    const { bridge, sync, failIdentity } = copyWith(false);
    const { result } = renderHook(() => useKioskMode(bridge, true));
    await act(() => vi.advanceTimersByTimeAsync(0));
    expect(result.current).toBe(false);
    failIdentity(true);
    await sync(false);
    await act(() => vi.advanceTimersByTimeAsync(0));
    expect(result.current).toBe(false);
    expect(hold).not.toHaveBeenCalled();
    cleanup();

    // It fails at the start: held when in doubt, until the next read works.
    const started = renderHook(() => useKioskMode(bridge, true));
    await act(() => vi.advanceTimersByTimeAsync(0));
    expect(hold).toHaveBeenCalledTimes(1);
    failIdentity(false);
    invoke.mockClear();
    await act(() => vi.advanceTimersByTimeAsync(READ_AGAIN_MS));
    expect(started.result.current).toBe(false);
    expect(invoke).toHaveBeenCalledWith("leave_kiosk_if_switched_off");
  } finally {
    vi.useRealTimers();
    vi.restoreAllMocks();
  }
});

test("the tablet leaves when it is switched off, and is held when it is on again", async () => {
  const { bridge, sync } = copyWith(undefined);
  const { result } = renderHook(() => useKioskMode(bridge, true));
  await waitFor(() => expect(hold).toHaveBeenCalledTimes(1));
  expect(invoke).not.toHaveBeenCalled();

  await sync(false);
  expect(invoke).toHaveBeenCalledWith("leave_kiosk_if_switched_off");
  expect(result.current).toBe(false);
  expect(hold).toHaveBeenCalledTimes(1);

  await sync(true);
  expect(hold).toHaveBeenCalledTimes(2);
  // Another setting changed: an admin who left with a code is not held again.
  await sync(true);
  expect(hold).toHaveBeenCalledTimes(2);
});

test("a tablet that starts with the switch off is not held", async () => {
  const { bridge } = copyWith(false);
  const { result } = renderHook(() => useKioskMode(bridge, true));
  await waitFor(() => expect(result.current).toBe(false));
  expect(hold).not.toHaveBeenCalled();
});
