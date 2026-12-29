// @vitest-environment jsdom
import type { Bridge } from "@heem/bridge";
import { cleanup, renderHook, waitFor } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import { onDevice } from "../platform/platform.fake";
import { readOwnDeviceSettings } from "./ownDeviceSettings";
import { readDeviceSetting, usePinnedAreas } from "./usePinnedAreas";

afterEach(cleanup);

const of = (device: string, setting_key: string, value: unknown) => ({
  owner: { type: "device", device },
  setting_key,
  value,
});
const four = (...keys: string[]) =>
  keys.map((pinned_key, at) => ({
    pin_position: at + 1,
    pinned_kind: "area",
    pinned_key,
  }));

/** The copy of the hall tablet, which also holds the kitchen's settings, first. */
function hallTablet() {
  return {
    request: async (type: string) =>
      type === "device_copy.identity_read"
        ? { type: "device_copy.identity", body: { device_id: "hall" } }
        : {
            body: {
              settings: [
                {
                  ...of(
                    "kitchen",
                    "pinned_areas",
                    four("timers", "lists", "chat", "overview"),
                  ),
                  version: 8,
                },
                { ...of("kitchen", "volume", 90), version: 9 },
                {
                  ...of(
                    "hall",
                    "pinned_areas",
                    four("assistant", "timers", "timeline", "chat"),
                  ),
                  version: 3,
                },
              ],
              waiting_changes: [
                of("kitchen", "volume", 80),
                of("hall", "volume", 20),
                of("hall", "volume", 30),
              ],
            },
          },
    on: () => () => {},
  } as unknown as Bridge;
}

test("a device reads its own settings, not those of another household device", async () => {
  const own = await readOwnDeviceSettings(hallTablet());
  expect(readDeviceSetting(own, "pinned_areas").saved).toEqual({
    owner: { type: "device", device: "hall" },
    version: 3,
  });
  // The newest of its own changes that wait.
  expect(readDeviceSetting(own, "volume").value).toBe(30);
});

test("the bar shows the four of this device", async () => {
  const bridge = hallTablet();
  const starting = ["assistant", "lists", "timeline", "chat"];
  const { result } = renderHook(() => usePinnedAreas(bridge, starting), {
    wrapper: onDevice(),
  });
  await waitFor(() =>
    expect(result.current[0]).toEqual([
      "assistant",
      "timers",
      "timeline",
      "chat",
    ]),
  );
});
