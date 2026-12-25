// @vitest-environment jsdom
import type { Bridge } from "@heem/bridge";
import { act, cleanup, renderHook, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { useKioskMode } from "./useKioskMode";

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
        ? { body: { device_id: "d1" } }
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
  return { bridge, sync };
}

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
