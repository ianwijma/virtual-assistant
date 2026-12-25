import type { Bridge } from "@heem/bridge";
import { expect, it } from "vitest";
import { createRouting } from "./serverRouting";

const IAN = "ian@home.example";
const NIGHT = {
  weekdays: ["monday", "tuesday"],
  start_minute: 1350,
  end_minute: 420,
};
const WEEKEND = { weekdays: ["sunday"], start_minute: 0, end_minute: 0 };
const NOON = { weekdays: ["friday"], start_minute: 720, end_minute: 780 };

const rule = (rule_id: string, targets: object[], more: object = {}) => ({
  rule_id,
  owner: { type: "person", person: "p1" },
  what: "everything",
  when: "always",
  targets,
  arrival: "sound",
  ...more,
});

const device = (id: string, name: string, more: object = {}) => ({
  device: id,
  name,
  kind: "personal",
  person: "p1",
  registered_at: 1,
  revoked: false,
  ...more,
});

/** A server that keeps the rules and the quiet hours, for several sessions. */
function server(rules: object[], windows: object[]) {
  const stored: Record<string, unknown> = {
    notification_routing_rules: rules,
    quiet_hours: { windows },
  };
  const bridge = {
    request: async (type: string, body: never) => {
      const reply = (kind: string, answer: object) => ({
        id: 1,
        re: 1,
        type: kind,
        body: answer,
      });
      if (type === "people.list") {
        return reply("people.listed", {
          people: [
            { person: "p1", email: IAN, name: "Ian", role: "admin" },
            { person: "p2", email: "s@home.example", name: "Sanne" },
          ],
        });
      }
      if (type === "devices.list") {
        return reply("devices.listed", {
          devices: [
            device("laptop", "Laptop", { form: "desktop" }),
            device("old", "Phone", { form: "phone", revoked: true }),
            device("p-1", "Phone", { form: "phone", registered_at: 5 }),
            device("p-2", "New phone", { form: "phone", registered_at: 9 }),
            device("s-1", "Phone", { form: "phone", person: "p2" }),
            device("tab", "Tablet", { kind: "household", person: undefined }),
          ],
        });
      }
      if (type === "settings.read") {
        const { setting_keys } = body as { setting_keys: string[] };
        return reply("settings.values", {
          values: setting_keys.map((setting_key) => ({
            setting_key,
            value: structuredClone(stored[setting_key]),
          })),
        });
      }
      for (const one of (
        body as { values: { setting_key: string; value: unknown }[] }
      ).values) {
        stored[one.setting_key] = one.value;
      }
      return reply("settings.written", { denied: [] });
    },
    on: () => () => {},
  } as unknown as Bridge;
  return { stored, session: () => createRouting(bridge) };
}

it("shows the phone the server falls back to, a schedule, and what is gone", async () => {
  const { session } = server(
    [
      rule("r1", [{ device: "s-1" }], {
        when: { schedule: { windows: [NOON] } },
      }),
      rule("r2", [{ device: "old" }, { person: "gone" }]),
    ],
    [NIGHT, WEEKEND],
  );
  const routing = await session().loadRouting(IAN);
  expect(routing.fallbackDeviceName).toBe("New phone");
  expect(routing.quietWindows).toHaveLength(2);
  expect(routing.rules[0]?.windows).toMatchObject([
    { weekdays: ["friday"], startMinute: 720, endMinute: 780 },
  ]);
  expect(routing.rules[0]?.where[0]?.targetName).toBe("Phone (Sanne)");
  expect(routing.rules[1]?.where.map((one) => one.targetName)).toEqual([
    "Removed device",
    "Removed person",
  ]);
  // Another person's own device is no choice: a rule goes to the person.
  expect(routing.targetChoices.map((one) => one.targetId)).toEqual([
    "laptop",
    "p-1",
    "p-2",
    "tab",
    "p2",
  ]);
});

it("saves a new rule with its schedule", async () => {
  const { stored, session } = server([], []);
  const routing = session();
  const loaded = await routing.loadRouting(IAN);
  const saved = await routing.saveRouting(IAN, {
    ...loaded,
    rules: [
      {
        ruleKey: "new-1",
        what: "Email",
        windows: [
          {
            windowKey: "new-1",
            weekdays: ["friday"],
            startMinute: 720,
            endMinute: 780,
          },
        ],
        where: [loaded.targetChoices[3] as (typeof loaded.targetChoices)[0]],
        how: "silently",
      },
    ],
  });
  expect(stored.notification_routing_rules).toEqual([
    rule("p1:new-1", [{ device: "tab" }], {
      what: { source: { source_name: "Email" } },
      when: { schedule: { windows: [NOON] } },
      arrival: "silent",
    }),
  ]);
  expect(saved.rules[0]?.ruleKey).toBe("p1:new-1");
});

it("two admins who save at once keep each other's changes", async () => {
  const { stored, session } = server(
    [rule("r1", [{ device: "tab" }]), rule("r2", [{ device: "laptop" }])],
    [NIGHT, WEEKEND],
  );
  const one = session();
  const two = session();
  const first = await one.loadRouting(IAN);
  const second = await two.loadRouting(IAN);

  // The first removes the weekend and rule 1; the second adds noon and changes rule 2.
  await one.saveRouting(IAN, {
    ...first,
    quietWindows: first.quietWindows.slice(0, 1),
    rules: first.rules.slice(1),
  });
  await two.saveRouting(IAN, {
    ...second,
    quietWindows: [
      ...second.quietWindows,
      {
        windowKey: "new-1",
        weekdays: ["friday"],
        startMinute: 720,
        endMinute: 780,
      },
    ],
    rules: second.rules.map((each) =>
      each.ruleKey === "r2" ? { ...each, how: "spoken" as const } : each,
    ),
  });
  expect(stored.quiet_hours).toEqual({ windows: [NIGHT, NOON] });
  expect(stored.notification_routing_rules).toEqual([
    rule("r2", [{ device: "laptop" }], { arrival: "spoken" }),
  ]);
});

it("the same window or rule changed by both is refused, and nothing is stored", async () => {
  const { stored, session } = server(
    [rule("r1", [{ device: "tab" }])],
    [NIGHT],
  );
  const one = session();
  const two = session();
  const first = await one.loadRouting(IAN);
  const second = await two.loadRouting(IAN);
  const from = (minute: number) =>
    first.quietWindows.map((each) => ({ ...each, startMinute: minute }));
  await one.saveRouting(IAN, {
    ...first,
    quietWindows: from(1260),
    rules: first.rules.map((each) => ({ ...each, how: "spoken" as const })),
  });
  const before = structuredClone(stored);
  await expect(
    two.saveRouting(IAN, { ...second, quietWindows: from(1200) }),
  ).rejects.toThrow("quiet hours were changed in another session");
  await expect(two.saveRouting(IAN, { ...second, rules: [] })).rejects.toThrow(
    "rule was changed in another session",
  );
  expect(stored).toEqual(before);
});
