import type { Bridge, DevicesListed, ListedDevice } from "@heem/bridge";
import { listPeopleOnServer } from "../../setup/firstRun";
import { ask } from "./ask";
import type {
  PersonRouting,
  RoutingHow,
  RoutingPerson,
  RoutingRule,
  RoutingTarget,
} from "./features";
import { readSetting, writeSetting } from "./serverSettings";
import { PartialSaveError } from "./useDraft";
import {
  type ServerWindow,
  type WeekWindow,
  windowContent,
  windowsForServer,
  windowsFromServer,
} from "./weekSchedule";

// The routing of a person on the real server: the household's rules that are
// theirs, their quiet hours, and the phone that is their fallback.

type ServerTarget = { device: string } | { person: string };
type ServerRule = {
  rule_id: string;
  owner: { type: "household" } | { type: "person"; person: string };
  what: "everything" | { source: { source_name: string } };
  when: "always" | { schedule: { windows: ServerWindow[] } };
  targets: ServerTarget[];
  arrival: "silent" | "sound" | "spoken";
};
type PersonOnServer = { id: string; name: string; email: string };
type Household = { people: PersonOnServer[]; devices: ListedDevice[] };

const RULES_KEY = "notification_routing_rules";
const QUIET_KEY = "quiet_hours";
const HOW_OF_ARRIVAL: Record<ServerRule["arrival"], RoutingHow> = {
  silent: "silently",
  sound: "sound",
  spoken: "spoken",
};
const ARRIVAL_OF_HOW: Record<RoutingHow, ServerRule["arrival"]> = {
  silently: "silent",
  sound: "sound",
  spoken: "spoken",
};

const same = (first: unknown, second: unknown) =>
  JSON.stringify(first) === JSON.stringify(second);

/** The phone the server falls back to: of several, the one registered last. */
export function phoneOf(
  personId: string,
  devices: readonly ListedDevice[],
): ListedDevice | undefined {
  return devices
    .filter(
      (one) =>
        one.person === personId &&
        one.kind === "personal" &&
        one.form === "phone" &&
        !one.revoked,
    )
    .reduce<ListedDevice | undefined>(
      (last, one) =>
        last === undefined || one.registered_at >= last.registered_at
          ? one
          : last,
      undefined,
    );
}

function targetOfDevice(
  device: ListedDevice,
  ownerId: string,
  people: readonly PersonOnServer[],
): RoutingTarget {
  const named = { targetId: device.device, targetName: device.name };
  if (device.kind !== "personal") {
    return { targetKind: "household-device", ...named };
  }
  if (device.person === ownerId) return { targetKind: "own-device", ...named };
  const holder = people.find((one) => one.id === device.person)?.name;
  return {
    targetKind: "other-device",
    targetId: device.device,
    targetName: holder ? `${device.name} (${holder})` : device.name,
  };
}

function targetOf(
  target: ServerTarget,
  ownerId: string,
  { people, devices }: Household,
): RoutingTarget {
  if ("person" in target) {
    const person = people.find((one) => one.id === target.person);
    return person
      ? { targetKind: "person", targetId: person.id, targetName: person.name }
      : {
          targetKind: "removed",
          targetId: `person:${target.person}`,
          targetName: "Removed person",
        };
  }
  const device = devices.find((one) => one.device === target.device);
  return device && !device.revoked
    ? targetOfDevice(device, ownerId, people)
    : {
        targetKind: "removed",
        targetId: `device:${target.device}`,
        targetName: "Removed device",
      };
}

/** A source name as it is shown: the server's own are in small letters. */
const sourceWords = (name: string) =>
  name.charAt(0).toUpperCase() + name.slice(1);

/** The server rule as the page shows it. */
function routingRuleOf(
  rule: ServerRule,
  ownerId: string,
  household: Household,
): RoutingRule {
  return {
    ruleKey: rule.rule_id,
    what:
      rule.what === "everything"
        ? "Everything"
        : sourceWords(rule.what.source.source_name),
    windows:
      rule.when === "always"
        ? []
        : windowsFromServer(rule.when.schedule.windows),
    where: rule.targets.map((target) => targetOf(target, ownerId, household)),
    how: HOW_OF_ARRIVAL[rule.arrival],
  };
}

function serverTargetOf(target: RoutingTarget): ServerTarget {
  if (target.targetKind === "person") return { person: target.targetId };
  if (target.targetKind !== "removed") return { device: target.targetId };
  const at = target.targetId.indexOf(":");
  const id = target.targetId.slice(at + 1);
  return target.targetId.startsWith("person:")
    ? { person: id }
    : { device: id };
}

/** The page's rule as the server stores it. */
function serverRuleOf(
  rule: RoutingRule,
  ruleId: string,
  ownerId: string,
): ServerRule {
  return {
    rule_id: ruleId,
    owner: { type: "person", person: ownerId },
    what:
      rule.what === "Everything"
        ? "everything"
        : { source: { source_name: rule.what } },
    when:
      rule.windows.length === 0
        ? "always"
        : { schedule: { windows: windowsForServer(rule.windows) } },
    targets: rule.where.map(serverTargetOf),
    arrival: ARRIVAL_OF_HOW[rule.how],
  };
}

const CHANGED_ELSEWHERE =
  "in another session. Discard your changes and reload to see it.";

/**
 * The stored rules of a person with the page's changes in them. What another
 * session did to the other rules stays. A rule both changed is a conflict.
 */
function mergedRules(
  /** The rules as the page read them. */
  base: { rules: ServerRule[]; shown: RoutingRule[] },
  draft: readonly RoutingRule[],
  stored: readonly ServerRule[],
  ownerId: string,
  taken: Set<string>,
): ServerRule[] {
  const wanted = new Map(draft.map((rule) => [rule.ruleKey, rule]));
  const next = [...stored];
  for (const shown of base.shown) {
    const rule = wanted.get(shown.ruleKey);
    wanted.delete(shown.ruleKey);
    if (rule !== undefined && same(rule, shown)) continue;
    const read = base.rules.find((one) => one.rule_id === shown.ruleKey);
    const at = next.findIndex((one) => one.rule_id === shown.ruleKey);
    if (at === -1 && rule === undefined) continue; // both removed it
    if (at === -1 || !same(next[at], read)) {
      throw new Error(`A rule was changed ${CHANGED_ELSEWHERE}`);
    }
    if (rule === undefined) next.splice(at, 1);
    else next[at] = serverRuleOf(rule, shown.ruleKey, ownerId);
  }
  for (const rule of wanted.values()) {
    let ruleId = `${ownerId}:${rule.ruleKey}`;
    while (taken.has(ruleId)) ruleId += "x";
    taken.add(ruleId);
    next.push(serverRuleOf(rule, ruleId, ownerId));
  }
  return next;
}

/** The stored quiet hours with the page's changes in them, in the same way. */
function mergedWindows(
  base: readonly WeekWindow[],
  draft: readonly WeekWindow[],
  stored: readonly WeekWindow[],
): WeekWindow[] {
  const contents = (windows: readonly WeekWindow[]) =>
    new Set(windows.map(windowContent));
  const wasShown = contents(base);
  const wanted = contents(draft);
  const isStored = contents(stored);
  const gone = base.filter((one) => !wanted.has(windowContent(one)));
  const isGone = contents(gone);
  if (gone.some((one) => !isStored.has(windowContent(one)))) {
    throw new Error(`The quiet hours were changed ${CHANGED_ELSEWHERE}`);
  }
  return [
    ...stored.filter((one) => !isGone.has(windowContent(one))),
    ...draft.filter((one) => {
      const content = windowContent(one);
      return !wasShown.has(content) && !isStored.has(content);
    }),
  ];
}

export function createRouting(bridge: Bridge) {
  // What the page last read for each person: the base of a save.
  const bases = new Map<
    string,
    { routing: PersonRouting; rules: ServerRule[] }
  >();

  async function context(personEmail: string) {
    const people = (await listPeopleOnServer(bridge)).flatMap((one) =>
      one.id === undefined
        ? []
        : [{ id: one.id, name: one.name, email: one.email }],
    );
    const person = people.find((one) => one.email === personEmail);
    if (!person) throw new Error("The server does not know this person.");
    const { devices } = (await ask(
      bridge,
      "devices.list",
      {},
      "devices.listed",
    )) as DevicesListed;
    return { person, household: { people, devices } };
  }
  const allRules = async () =>
    ((await readSetting(bridge, { type: "household" }, RULES_KEY)) ??
      []) as ServerRule[];
  const ownedBy = (rule: ServerRule, personId: string) =>
    rule.owner.type === "person" && rule.owner.person === personId;
  const quietOf = async (personId: string) => {
    const value = (await readSetting(
      bridge,
      { type: "person", person: personId },
      QUIET_KEY,
    )) as { windows?: ServerWindow[] } | null | undefined;
    return windowsFromServer(value?.windows ?? []);
  };

  async function load(personEmail: string): Promise<PersonRouting> {
    const { person, household } = await context(personEmail);
    const rules = (await allRules()).filter((rule) => ownedBy(rule, person.id));
    const { people, devices } = household;
    const routing: PersonRouting = {
      personName: person.name,
      fallbackDeviceName: phoneOf(person.id, devices)?.name ?? "",
      quietWindows: await quietOf(person.id),
      rules: rules.map((rule) => routingRuleOf(rule, person.id, household)),
      targetChoices: [
        ...devices
          .filter((one) => !one.revoked)
          .map((one) => targetOfDevice(one, person.id, people))
          .filter((one) => one.targetKind !== "other-device")
          .sort(
            (first, second) =>
              Number(first.targetKind === "household-device") -
              Number(second.targetKind === "household-device"),
          ),
        ...people
          .filter((one) => one.id !== person.id)
          .map((one) => targetOf({ person: one.id }, person.id, household)),
      ],
    };
    bases.set(personEmail, { routing, rules });
    return routing;
  }

  async function save(
    personEmail: string,
    routing: PersonRouting,
  ): Promise<PersonRouting> {
    const { person, household } = await context(personEmail);
    if (!bases.has(personEmail)) await load(personEmail);
    const base = bases.get(personEmail);
    if (!base) throw new Error("The routing was not read yet.");
    // The draft is applied to what the server holds now, as a change from what
    // the page showed, so another session's edits are not undone.
    const fresh = await allRules();
    const owned = fresh.filter((rule) => ownedBy(rule, person.id));
    const nextOwned = mergedRules(
      { rules: base.rules, shown: base.routing.rules },
      routing.rules,
      owned,
      person.id,
      new Set(fresh.map((rule) => rule.rule_id)),
    );
    const storedQuiet = await quietOf(person.id);
    const nextQuiet = mergedWindows(
      base.routing.quietWindows,
      routing.quietWindows,
      storedQuiet,
    );

    const rulesChanged = !same(nextOwned, owned);
    if (rulesChanged) {
      await writeSetting(bridge, { type: "household" }, RULES_KEY, [
        ...fresh.filter((rule) => !ownedBy(rule, person.id)),
        ...nextOwned,
      ]);
    }
    if (!same(nextQuiet, storedQuiet)) {
      try {
        await writeSetting(
          bridge,
          { type: "person", person: person.id },
          QUIET_KEY,
          { windows: windowsForServer(nextQuiet) },
        );
      } catch (error) {
        if (!rulesChanged) throw error;
        // The rules are stored: what was written is what the page shows as
        // saved now, with the permanent rule keys, and only the quiet hours
        // stay pending. No reload is needed, so a lost link cannot hide it.
        const stored: PersonRouting = {
          ...base.routing,
          rules: nextOwned.map((rule) =>
            routingRuleOf(rule, person.id, household),
          ),
        };
        bases.set(personEmail, { routing: stored, rules: nextOwned });
        throw new PartialSaveError(
          error instanceof Error ? error.message : String(error),
          stored,
          { ...stored, quietWindows: routing.quietWindows },
        );
      }
    }
    return load(personEmail);
  }

  return {
    async listRoutingPeople(): Promise<RoutingPerson[]> {
      return (await listPeopleOnServer(bridge)).map((one) => ({
        personEmail: one.email,
        personName: one.name,
      }));
    },
    loadRouting: load,
    saveRouting: save,
  };
}
