import type { Bridge, Envelope } from "@heem/bridge";
import { expect, it } from "vitest";
import { bridgeSettingsStore } from "./bridgeStore";

const thisDevice = { type: "device", device: "d1" } as const;

function bridgeAnswering(answer: (type: string, n: number) => unknown) {
  let n = 0;
  return {
    async request(type: string): Promise<Envelope> {
      return { type: "reply", id: 1, re: 1, body: answer(type, n++) };
    },
  } as unknown as Bridge;
}

it("gives a refused change back with the current value", async () => {
  const bridge = bridgeAnswering((type) =>
    type === "device_copy.setting_save"
      ? {
          owner: thisDevice,
          setting_key: "density",
          outcome: {
            type: "refused",
            current_value: "roomy",
            current_version: 4,
          },
        }
      : {},
  );

  const outcome = await bridgeSettingsStore(bridge, thisDevice).save([
    { change: "c1", setting_key: "density", value: "compact", based_on: 3 },
  ]);

  expect(outcome).toEqual({
    applied: [],
    refused: [{ change: "c1", current: "roomy", version: 4 }],
    denied: [],
  });
});

it("reads only the settings of this device", async () => {
  const bridge = bridgeAnswering(() => ({
    settings: [
      { owner: thisDevice, setting_key: "density", value: "roomy", version: 2 },
      {
        owner: { type: "device", device: "d2" },
        setting_key: "density",
        value: "compact",
        version: 5,
      },
      {
        owner: { type: "household" },
        setting_key: "glass_level",
        value: "solid",
        version: 1,
      },
    ],
  }));

  expect(await bridgeSettingsStore(bridge, thisDevice).load()).toEqual([
    { setting_key: "density", value: "roomy", version: 2 },
  ]);
});

it("keeps the answers already given when a later save fails", async () => {
  const bridge = {
    async request(_type: string, body: { setting_key: string }) {
      if (body.setting_key === "glass_level") throw new Error("down");
      return {
        type: "reply",
        id: 1,
        re: 1,
        body: {
          owner: thisDevice,
          setting_key: body.setting_key,
          outcome: { type: "applied", version: 2 },
        },
      };
    },
  } as unknown as Bridge;

  const outcome = await bridgeSettingsStore(bridge, thisDevice).save([
    { change: "c1", setting_key: "density", value: "roomy" },
    { change: "c2", setting_key: "glass_level", value: "solid" },
    { change: "c3", setting_key: "chat_text_size", value: "large" },
  ]);

  expect(outcome.applied.map((a) => a.change)).toEqual(["c1"]);
  expect(outcome.unsent).toEqual(["c2", "c3"]);
});
