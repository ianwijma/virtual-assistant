import type { Bridge, Weekday } from "@heem/bridge";
import { expect, it } from "vitest";
import type { PersonRouting, RoutingRule } from "./features";
import { createRouting } from "./serverRouting";
import type { WeekWindow } from "./weekSchedule";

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

const window = (
  windowKey: string,
  weekdays: Weekday[],
  startMinute: number,
  endMinute: number,
): WeekWindow => ({ windowKey, weekdays, startMinute, endMinute });
const NOON_HERE = window("new-1", ["friday"], 720, 780);

/** A server that keeps the rules and the quiet hours, for several sessions. */
function server(rules: object[], windows: object[]) {
  const stored: Record<string, unknown> = {
    notification_routing_rules: rules,
    quiet_hours: { windows },
  };
  // The answers of the next writes that are lost after they were stored.
  // `down`: a write does not arrive at all.
  const link = { lost: 0, writes: 0, down: false };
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
            device("p-2", "Phone", { form: "phone", registered_at: 9 }),
            device("s-1", "Phone", { form: "phone", person: "p2" }),
            device("g-1", "Phone", { form: "phone", person: "gone" }),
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
      if (link.down) throw new Error("The connection was lost.");
      for (const one of (
        body as { values: { setting_key: string; value: unknown }[] }
      ).values) {
        stored[one.setting_key] = structuredClone(one.value);
      }
      link.writes += 1;
      if (link.lost > 0) {
        link.lost -= 1;
        throw new Error("The connection was lost.");
      }
      return reply("settings.written", { denied: [] });
    },
    on: () => () => {},
  } as unknown as Bridge;
  return { stored, link, session: () => createRouting(bridge) };
}

const withHow = (routing: PersonRouting, key: string, how: "spoken") => ({
  ...routing,
  rules: routing.rules.map((one) =>
    one.ruleKey === key ? { ...one, how } : one,
  ),
});

const newRule = (loaded: PersonRouting): RoutingRule => ({
  ruleKey: "rule-abc",
  what: { sourceName: "Email" },
  windows: [NOON_HERE],
  where: loaded.targetChoices.filter((one) => one.targetId === "tab"),
  how: "silently",
});
const NEW_STORED = rule("rule-abc", [{ device: "tab" }], {
  what: { source: { source_name: "Email" } },
  when: { schedule: { windows: [NOON] } },
  arrival: "silent",
});

it("shows the phone the server falls back to, a schedule, and what is gone", async () => {
  const { session } = server(
    [
      rule("r1", [{ device: "s-1" }], {
        when: { schedule: { windows: [NOON] } },
      }),
      rule("r2", [{ device: "old" }, { person: "gone" }, { device: "g-1" }]),
    ],
    [NIGHT, WEEKEND],
  );
  const routing = await session().loadRouting(IAN);
  // Of two phones with one name, the one registered last.
  expect(routing.fallbackDeviceId).toBe("p-2");
  expect(routing.quietWindows).toHaveLength(2);
  expect(routing.rules[0]?.windows).toMatchObject([
    { weekdays: ["friday"], startMinute: 720, endMinute: 780 },
  ]);
  expect(routing.rules[0]?.where[0]?.targetName).toBe("Phone (Sanne)");
  // The last one is there, but the person it belongs to was removed.
  expect(routing.rules[1]?.where.map((one) => one.targetName)).toEqual([
    "Removed device",
    "Removed person",
    "Removed device",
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

it("two admins who save at once keep each other's changes, and other owners' rules stay", async () => {
  const household = rule("h", [{ device: "tab" }], {
    owner: { type: "household" },
  });
  const sannes = rule("s", [{ device: "s-1" }], {
    owner: { type: "person", person: "p2" },
  });
  const { stored, session } = server(
    [
      household,
      rule("r1", [{ device: "tab" }]),
      sannes,
      rule("r2", [{ device: "laptop" }]),
    ],
    [NIGHT, WEEKEND],
  );
  const one = session();
  const two = session();
  const first = await one.loadRouting(IAN);
  const second = await two.loadRouting(IAN);

  // The first removes the weekend and rule 1, and adds a rule and Wednesday.
  await one.saveRouting(
    IAN,
    {
      ...first,
      quietWindows: [
        window(
          first.quietWindows[0]?.windowKey ?? "",
          ["monday", "tuesday", "wednesday"],
          1350,
          420,
        ),
      ],
      rules: [...first.rules.slice(1), newRule(first)],
    },
    first,
  );
  // The second moves Monday and Tuesday, adds noon and changes rule 2.
  await two.saveRouting(
    IAN,
    {
      ...withHow(second, "r2", "spoken"),
      quietWindows: [
        window(
          second.quietWindows[0]?.windowKey ?? "",
          ["monday", "tuesday"],
          1260,
          420,
        ),
        ...second.quietWindows.slice(1),
        NOON_HERE,
      ],
    },
    second,
  );
  expect(stored.quiet_hours).toEqual({
    windows: [
      { ...NIGHT, start_minute: 1260 },
      { ...NIGHT, weekdays: ["wednesday"] },
      NOON,
    ],
  });
  expect(stored.notification_routing_rules).toEqual([
    household,
    sannes,
    rule("r2", [{ device: "laptop" }], { arrival: "spoken" }),
    NEW_STORED,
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
  await one.saveRouting(
    IAN,
    { ...withHow(first, "r1", "spoken"), quietWindows: from(1260) },
    first,
  );
  const before = structuredClone(stored);
  await expect(
    two.saveRouting(IAN, { ...second, quietWindows: from(1200) }, second),
  ).rejects.toThrow("quiet hours were changed in another session");
  await expect(
    two.saveRouting(IAN, { ...second, rules: [] }, second),
  ).rejects.toThrow("rule was changed in another session");
  expect(stored).toEqual(before);
});

it("a retry of a write that never arrived does not bring back what another admin removed", async () => {
  const { stored, link, session } = server([], [NIGHT]);
  const one = session();
  const two = session();
  const first = await one.loadRouting(IAN);
  const second = await two.loadRouting(IAN);
  const moved = {
    ...first,
    quietWindows: first.quietWindows.map((each) => ({
      ...each,
      startMinute: 1260,
    })),
  };
  link.down = true;
  await expect(one.saveRouting(IAN, moved, first)).rejects.toThrow("lost");
  link.down = false;
  await two.saveRouting(IAN, { ...second, quietWindows: [] }, second);
  await expect(one.saveRouting(IAN, moved, first)).rejects.toThrow(
    "quiet hours were changed in another session",
  );
  expect(stored.quiet_hours).toEqual({ windows: [] });
});

it("saves again after an answer was lost, also when the draft changed since", async () => {
  const { stored, link, session } = server(
    [rule("r1", [{ device: "tab" }])],
    [NIGHT],
  );
  const routing = session();
  const base = await routing.loadRouting(IAN);
  const draft: PersonRouting = {
    ...base,
    rules: [...withHow(base, "r1", "spoken").rules, newRule(base)],
    quietWindows: [...base.quietWindows, NOON_HERE],
  };
  link.lost = 1;
  await expect(routing.saveRouting(IAN, draft, base)).rejects.toThrow("lost");
  // The rules were stored. Saved again: one new rule, and no conflict.
  const saved = await routing.saveRouting(IAN, draft, base);
  const both = [
    rule("r1", [{ device: "tab" }], { arrival: "spoken" }),
    NEW_STORED,
  ];
  expect(stored.notification_routing_rules).toEqual(both);
  expect(stored.quiet_hours).toEqual({ windows: [NIGHT, NOON] });
  // The keys of the draft stay, so an open sheet still finds its row.
  expect(saved.rules.map((one) => one.ruleKey)).toEqual(["r1", "rule-abc"]);
  expect(saved.quietWindows[1]?.windowKey).toBe("new-1");

  // Lost again, and undone before the next save.
  link.lost = 1;
  await expect(
    routing.saveRouting(IAN, { ...saved, rules: [] }, saved),
  ).rejects.toThrow("lost");
  expect(stored.notification_routing_rules).toEqual([]);
  await routing.saveRouting(IAN, saved, saved);
  expect(stored.notification_routing_rules).toEqual(both);

  // Nothing changed: nothing is written.
  const { writes } = link;
  await routing.saveRouting(IAN, saved, saved);
  expect(link.writes).toBe(writes);
});
