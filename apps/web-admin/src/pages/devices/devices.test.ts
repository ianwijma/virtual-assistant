import type { Bridge } from "@heem/bridge";
import { describe, expect, it } from "vitest";
import { changedValues, changedWithFollowing } from "./deviceSettings";
import { createDevicesApi } from "./index";

/** A bridge that records the requests and answers each with the next reply. */
function fakeBridge(replies: { type: string; body: unknown }[]) {
  const sent: { type: string; body: unknown }[] = [];
  const bridge = {
    request: async (type: string, body: unknown) => {
      sent.push({ type, body });
      return replies.shift();
    },
  } as unknown as Bridge;
  return { bridge, sent };
}

describe("the devices api", () => {
  it("sends devices.rename", async () => {
    const { bridge, sent } = fakeBridge([{ type: "devices.done", body: {} }]);
    await createDevicesApi(bridge).rename("d1", "Kitchen tablet");
    expect(sent).toEqual([
      {
        type: "devices.rename",
        body: { device: "d1", name: "Kitchen tablet" },
      },
    ]);
  });

  it("throws a line when the server refuses", async () => {
    const { bridge } = fakeBridge([
      { type: "admin.refused", body: { reason: "invalid_value" } },
    ]);
    await expect(createDevicesApi(bridge).rename("d1", " ")).rejects.toThrow(
      "did not accept",
    );
  });
});

describe("changedWithFollowing", () => {
  const key = "conversation_silence_seconds";
  it("writes null when a line follows the household again", () => {
    expect(
      changedWithFollowing(
        { settings: { [key]: 45 }, following: { [key]: false } },
        { settings: { [key]: 30 }, following: { [key]: true } },
      ),
    ).toEqual([{ setting_key: key, value: null }]);
  });
  it("writes the shown value when a line stops following with no new value", () => {
    expect(
      changedWithFollowing(
        { settings: { [key]: 30 }, following: { [key]: true } },
        { settings: { [key]: 30 }, following: { [key]: false } },
      ),
    ).toEqual([{ setting_key: key, value: 30 }]);
  });
});

describe("changedValues", () => {
  it("sends the night fields as one object, also when only Night screen changed", () => {
    const saved = {
      night_screen: "clock",
      night_starts_at: "21:00",
      night_ends_at: "07:00",
    };
    expect(
      changedValues(saved, { ...saved, night_screen: "figure_asleep" }),
    ).toEqual([
      {
        setting_key: "night_screen",
        value: { ...saved, night_screen: "figure_asleep" },
      },
    ]);
  });
});
