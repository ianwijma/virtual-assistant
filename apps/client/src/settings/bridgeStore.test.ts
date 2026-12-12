import type { Bridge, Envelope } from "@heem/bridge";
import { expect, it } from "vitest";
import { bridgeSettingsStore } from "./bridgeStore";

it("gives a refused change back with the current value", async () => {
  const bridge = {
    async request(type: string): Promise<Envelope> {
      const body =
        type === "device_copy.setting_save"
          ? {
              owner: { type: "household" },
              setting_key: "density",
              outcome: {
                type: "refused",
                current_value: "roomy",
                current_version: 4,
              },
            }
          : {};
      return { type: "reply", id: 1, re: 1, body };
    },
  } as unknown as Bridge;

  const outcome = await bridgeSettingsStore(bridge).save([
    { change: "c1", setting_key: "density", value: "compact", based_on: 3 },
  ]);

  expect(outcome).toEqual({
    applied: [],
    refused: [{ change: "c1", current: "roomy", version: 4 }],
    denied: [],
  });
});
