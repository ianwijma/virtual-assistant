import type { Bridge, Envelope } from "@heem/bridge";
import { expect, it, vi } from "vitest";
import { bridgeSettingsStore } from "./bridgeStore";
import { deviceList, type SettledSettings, sayMoreSetting } from "./store";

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

it("reads and saves the household devices that may say more as the person's", async () => {
  const person = { type: "person", person: "p1" } as const;
  const saved: unknown[] = [];
  const bridge = {
    async request(type: string, body: unknown): Promise<Envelope> {
      if (type === "device_copy.settings_save") saved.push(body);
      const answer =
        type === "device_copy.settings_save"
          ? {
              results: [
                {
                  owner: person,
                  setting_key: sayMoreSetting,
                  outcome: { type: "applied", version: 8 },
                },
              ],
            }
          : {
              waiting_changes: [],
              settings: [
                {
                  owner: person,
                  setting_key: sayMoreSetting,
                  value: ["tablet", "hall"],
                  version: 7,
                },
              ],
            };
      return { type: "reply", id: 1, re: 1, body: answer };
    },
  } as unknown as Bridge;
  const store = bridgeSettingsStore(
    bridge,
    thisDevice,
    Promise.resolve(person),
  );

  const read = (await store.load()).find(
    (setting) => setting.setting_key === sayMoreSetting,
  );
  expect(read).toEqual({
    setting_key: sayMoreSetting,
    value: deviceList(["hall", "tablet"]),
    version: 7,
  });
  const outcome = await store.save([
    {
      change: "c1",
      setting_key: sayMoreSetting,
      value: deviceList(["hall"]),
      based_on: 7,
    },
  ]);
  expect(outcome.applied).toHaveLength(1);
  expect(saved).toEqual([
    {
      changes: [
        {
          owner: person,
          setting_key: sayMoreSetting,
          value: ["hall"],
          based_on_version: 7,
        },
      ],
    },
  ]);
});

it("offers only the switches the person changed, and Keep clears the card", async () => {
  const person = { type: "person", person: "p1" } as const;
  const dismissed: unknown[] = [];
  const bridge = {
    async request(type: string, body: unknown): Promise<Envelope> {
      const answers: Record<string, unknown> = {
        "device_copy.settings_save": {
          results: [
            {
              owner: person,
              setting_key: sayMoreSetting,
              outcome: { type: "stale", current_value: [], current_version: 9 },
            },
          ],
        },
        // The core put the person's own switch on top of what stands.
        "device_copy.sync_state_read": {
          refused_changes: [
            {
              change_id: "r1",
              setting_owner: person,
              setting_key: sayMoreSetting,
              yours: { type: "setting", setting_value: ["hall"] },
            },
          ],
        },
      };
      if (type === "device_copy.refused_change_dismiss") dismissed.push(body);
      return { type: "reply", id: 1, re: 1, body: answers[type] ?? {} };
    },
  } as unknown as Bridge;
  const store = bridgeSettingsStore(
    bridge,
    thisDevice,
    Promise.resolve(person),
  );
  const outcome = await store.save([
    {
      change: "c1",
      setting_key: sayMoreSetting,
      // The kitchen was on when this was made, and is off by now.
      value: deviceList(["hall", "kitchen"]),
      based_on: 7,
    },
  ]);
  expect(outcome.refused).toEqual([
    {
      change: "c1",
      yours: deviceList(["hall"]),
      current: deviceList([]),
      version: 9,
    },
  ]);
  store.dismissRefused?.(sayMoreSetting);
  await vi.waitFor(() => expect(dismissed).toEqual([{ change_id: "r1" }]));
});

it("reads only the settings of this device", async () => {
  const bridge = bridgeAnswering(() => ({
    waiting_changes: [],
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

it("reads the accent as one word, also when it follows the household", async () => {
  for (const [value, word] of [
    [{ accent_name: "ember" }, "ember"],
    [null, "follow_household"],
  ] as const) {
    const bridge = bridgeAnswering(() => ({
      waiting_changes: [],
      settings: [
        { owner: thisDevice, setting_key: "accent", value, version: 2 },
      ],
    }));
    const loaded = await bridgeSettingsStore(bridge, thisDevice).load();
    expect(loaded.find((s) => s.setting_key === "accent")).toEqual({
      setting_key: "accent",
      value: word,
      version: 2,
    });
  }
});

it("keeps own colours when they wait, are stale or are saved", async () => {
  const colours = {
    first: { light: "#112233", dark: "#223344" },
    second: { light: "#445566", dark: "#556677" },
  };
  const wire = {
    accent_name: "own",
    accent_own_first_light_colour: "#112233",
    accent_own_first_dark_colour: "#223344",
    accent_own_second_light_colour: "#445566",
    accent_own_second_dark_colour: "#556677",
  };
  const value = { kind: "own_accent", colours } as const;
  const sent: unknown[] = [];
  const bridge = {
    async request(type: string, body: { changes: { value: unknown }[] }) {
      if (type === "device_copy.settings_read")
        return {
          body: {
            settings: [],
            waiting_changes: [
              {
                owner: thisDevice,
                setting_key: "accent",
                value: wire,
                based_on_version: 2,
              },
            ],
          },
        };
      sent.push(body.changes[0].value);
      const outcome = {
        type: "stale",
        current_value: wire,
        current_version: 3,
      };
      return {
        body: {
          results: [{ owner: thisDevice, setting_key: "accent", outcome }],
        },
      };
    },
  } as unknown as Bridge;
  const store = bridgeSettingsStore(bridge, thisDevice);

  const loaded = await store.load();
  expect(loaded.find((s) => s.setting_key === "accent")?.value).toEqual(value);
  const outcome = await store.save([
    { change: "c1", setting_key: "accent", value, based_on: 2 },
  ]);
  expect(sent).toEqual([wire]);
  expect(outcome.refused).toEqual([
    { change: "c1", current: value, version: 3 },
  ]);
});

it("saves the accent as an object or null, and reads a stale one", async () => {
  const sent: unknown[] = [];
  const bridge = {
    async request(_type: string, body: { changes: { value: unknown }[] }) {
      sent.push(body.changes[0].value);
      return {
        type: "reply",
        id: 1,
        re: 1,
        body: {
          results: [
            {
              owner: thisDevice,
              setting_key: "accent",
              outcome: {
                type: "stale",
                current_value: { accent_name: "moss" },
                current_version: 4,
              },
            },
          ],
        },
      };
    },
  } as unknown as Bridge;
  const store = bridgeSettingsStore(bridge, thisDevice);

  const outcome = await store.save([
    { change: "c1", setting_key: "accent", value: "ember", based_on: 3 },
  ]);
  await store.save([
    { change: "c2", setting_key: "accent", value: "follow_household" },
  ]);

  expect(sent).toEqual([{ accent_name: "ember" }, null]);
  expect(outcome.refused).toEqual([
    { change: "c1", current: "moss", version: 4 },
  ]);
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

it("keeps a change the core could not queue to retry", async () => {
  const bridge = bridgeAnswering(() => ({
    results: [
      {
        owner: thisDevice,
        setting_key: "density",
        outcome: { type: "invalid", reason: "storage" },
      },
    ],
  }));

  const outcome = await bridgeSettingsStore(bridge, thisDevice).save([
    { change: "c1", setting_key: "density", value: "roomy" },
  ]);

  expect(outcome.denied).toEqual([]);
  expect(outcome.unsent).toEqual(["c1"]);
});

it("shows kept changes on load and reports a late refusal when they settle", async () => {
  let kept = true;
  let settledHandler: (body: unknown) => void = () => {};
  const bridge = {
    async request() {
      return {
        type: "reply",
        id: 1,
        re: 1,
        body: {
          settings: kept
            ? []
            : [
                {
                  owner: thisDevice,
                  setting_key: "density",
                  value: "compact",
                  version: 4,
                },
              ],
          waiting_changes: kept
            ? [
                {
                  owner: thisDevice,
                  setting_key: "density",
                  value: "roomy",
                  based_on_version: 3,
                },
              ]
            : [],
        },
      };
    },
    on(_type: string, handler: (body: unknown) => void) {
      settledHandler = handler;
      return () => {};
    },
  } as unknown as Bridge;
  const store = bridgeSettingsStore(bridge, thisDevice);

  await store.load();
  expect(store.waiting?.()).toEqual(["density"]);

  const settled = new Promise<SettledSettings>((resolve) =>
    store.onSettled?.(resolve),
  );
  kept = false;
  settledHandler({
    results: [
      {
        owner: thisDevice,
        setting_key: "density",
        outcome: {
          type: "stale",
          current_value: "compact",
          current_version: 4,
        },
      },
    ],
  });
  const result = await settled;

  expect(result.waiting).toEqual([]);
  expect(result.saved.find((s) => s.setting_key === "density")?.version).toBe(
    4,
  );
  expect(result.refused).toHaveLength(1);
  expect(result.refused[0]?.change.value).toBe("roomy");
});

it("shows a kept change as the value on load", async () => {
  const bridge = bridgeAnswering(() => ({
    settings: [
      {
        owner: thisDevice,
        setting_key: "density",
        value: "compact",
        version: 3,
      },
    ],
    waiting_changes: [
      {
        owner: thisDevice,
        setting_key: "density",
        value: "roomy",
        based_on_version: 3,
      },
    ],
  }));
  const loaded = await bridgeSettingsStore(bridge, thisDevice).load();
  expect(loaded.find((s) => s.setting_key === "density")).toEqual({
    setting_key: "density",
    value: "roomy",
    version: 3,
  });
});

it("reports a refusal that comes before the Save reply", async () => {
  let settledHandler: (body: unknown) => void = () => {};
  let reply!: (body: unknown) => void;
  const stale = {
    owner: thisDevice,
    setting_key: "density",
    outcome: { type: "stale", current_value: "compact", current_version: 4 },
  };
  const bridge = {
    async request(type: string) {
      if (type === "device_copy.settings_save")
        return new Promise((resolve) => {
          reply = (body) => resolve({ type: "reply", id: 1, re: 1, body });
        });
      return {
        type: "reply",
        id: 1,
        re: 1,
        body: {
          settings: [
            {
              owner: thisDevice,
              setting_key: "density",
              value: "compact",
              version: 4,
            },
          ],
          waiting_changes: [],
        },
      };
    },
    on(_type: string, handler: (body: unknown) => void) {
      settledHandler = handler;
      return () => {};
    },
  } as unknown as Bridge;
  const store = bridgeSettingsStore(bridge, thisDevice);
  const settled = new Promise<SettledSettings>((resolve) =>
    store.onSettled?.(resolve),
  );
  const saving = store.save([
    { change: "c1", setting_key: "density", value: "roomy", based_on: 3 },
  ]);
  await Promise.resolve();
  await Promise.resolve();
  settledHandler({ results: [stale] });
  expect((await settled).refused).toHaveLength(1);
  reply({
    results: [
      {
        owner: thisDevice,
        setting_key: "density",
        outcome: { type: "waiting" },
      },
    ],
  });
  const outcome = await saving;
  expect(outcome.refused).toEqual([
    { change: "c1", current: "compact", version: 4 },
  ]);
  expect(store.waiting?.()).toEqual([]);
});
