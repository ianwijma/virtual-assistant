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

it("gives a stale change back with the current value", async () => {
  const bridge = bridgeAnswering((type) =>
    type === "device_copy.settings_save"
      ? {
          results: [
            {
              owner: thisDevice,
              setting_key: "density",
              outcome: {
                type: "stale",
                current_value: "roomy",
                current_version: 4,
              },
            },
          ],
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

  const loaded = await bridgeSettingsStore(bridge, thisDevice).load();
  // Written values keep their version; the rest show their default, no version.
  expect(loaded.find((s) => s.setting_key === "density")).toEqual({
    setting_key: "density",
    value: "roomy",
    version: 2,
  });
  expect(loaded.find((s) => s.setting_key === "other_sounds")).toEqual({
    setting_key: "other_sounds",
    value: true,
  });
  expect(loaded.find((s) => s.setting_key === "glass_level")?.value).toBe(
    "clear",
  );
});

it("waits for the device before it saves", async () => {
  const sent: unknown[] = [];
  const bridge = {
    async request(_type: string, body: { changes: { owner: unknown }[] }) {
      sent.push(body.changes[0].owner);
      return {
        type: "reply",
        id: 1,
        re: 1,
        body: {
          results: [
            {
              owner: thisDevice,
              setting_key: "density",
              outcome: { type: "waiting" },
            },
          ],
        },
      };
    },
  } as unknown as Bridge;
  let known!: (owner: typeof thisDevice) => void;
  const store = bridgeSettingsStore(
    bridge,
    new Promise<typeof thisDevice>((resolve) => {
      known = resolve;
    }),
  );

  const saving = store.save([
    { change: "c1", setting_key: "density", value: "roomy" },
  ]);
  await Promise.resolve();
  expect(sent).toEqual([]);
  known(thisDevice);
  const outcome = await saving;
  expect(sent).toEqual([thisDevice]);
  expect(outcome.waiting).toEqual(["density"]);
});

it("sends one batch and maps each result", async () => {
  const requests: string[] = [];
  const bridge = {
    async request(type: string, body: { changes: { setting_key: string }[] }) {
      requests.push(type);
      const outcomes: Record<string, unknown> = {
        density: { type: "applied", version: 2 },
        glass_level: { type: "waiting" },
        chat_text_size: { type: "denied", reason: "not_allowed" },
      };
      return {
        type: "reply",
        id: 1,
        re: 1,
        body: {
          results: body.changes.map((c) => ({
            owner: thisDevice,
            setting_key: c.setting_key,
            outcome: outcomes[c.setting_key],
          })),
        },
      };
    },
  } as unknown as Bridge;

  const outcome = await bridgeSettingsStore(bridge, thisDevice).save([
    { change: "c1", setting_key: "density", value: "roomy", based_on: 1 },
    { change: "c2", setting_key: "glass_level", value: "solid", based_on: 1 },
    { change: "c3", setting_key: "chat_text_size", value: "large" },
  ]);

  expect(requests).toEqual(["device_copy.settings_save"]);
  expect(outcome.applied.map((a) => [a.change, a.version])).toEqual([
    ["c1", 2],
    ["c2", 1],
  ]);
  expect(outcome.denied).toEqual(["c3"]);
});

it("leaves every change unsent when the batch fails", async () => {
  const bridge = {
    async request() {
      throw new Error("down");
    },
  } as unknown as Bridge;

  const outcome = await bridgeSettingsStore(bridge, thisDevice).save([
    { change: "c1", setting_key: "density", value: "roomy" },
    { change: "c2", setting_key: "glass_level", value: "solid" },
  ]);

  expect(outcome.applied).toEqual([]);
  expect(outcome.unsent).toEqual(["c1", "c2"]);
});
