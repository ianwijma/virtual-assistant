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
import {
  joinedWindows,
  mergedRules,
  mergedWindows,
  type ServerRule,
  type ServerTarget,
} from "./routingMerge";
import { readSetting, writeSetting } from "./serverSettings";
import { PartialSaveError } from "./useDraft";
import { type ServerWindow, windowsFromServer } from "./weekSchedule";

// The routing of a person on the real server: the household's rules that are
// theirs, their quiet hours, and the phone that is their fallback.

type PersonOnServer = { id: string; name: string; email: string };
type Household = { people: PersonOnServer[]; devices: ListedDevice[] };
type Context = { person: PersonOnServer; household: Household };

const RULES_KEY = "notification_routing_rules";
const QUIET_KEY = "quiet_hours";
const HOW_OF_ARRIVAL: Record<ServerRule["arrival"], RoutingHow> = {
  silent: "silently",
  sound: "sound",
  spoken: "spoken",
};

const same = (first: unknown, second: unknown) =>
  JSON.stringify(first) === JSON.stringify(second);

/** The phone the server falls back to: of several, the one registered last. */
function phoneOf(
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
  const holder = people.find((one) => one.id === device.person);
  // Removing a person does not remove their devices, but nothing reaches them.
  if (device.revoked || !holder) {
    return {
      targetKind: "removed",
      targetId: `device:${device.device}`,
      targetName: "Removed device",
    };
  }
  return {
    targetKind: "other-device",
    targetId: device.device,
    targetName: `${device.name} (${holder.name})`,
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

/** What is stored, as the page shows it. The windows of `draft` keep their keys. */
function routingOf(
  { person, household }: Context,
  rules: readonly ServerRule[],
  quietWindows: readonly ServerWindow[],
  draft?: PersonRouting,
): PersonRouting {
  const { people, devices } = household;
  const phone = phoneOf(person.id, devices);
  return {
    personName: person.name,
    fallbackDeviceId: phone?.device ?? "",
    fallbackDeviceName: phone?.name ?? "",
    quietWindows: windowsFromServer(quietWindows, draft?.quietWindows),
    rules: rules.map(
      (rule): RoutingRule => ({
        ruleKey: rule.rule_id,
        what:
          rule.what === "everything"
            ? "everything"
            : { sourceName: rule.what.source.source_name },
        windows:
          rule.when === "always"
            ? []
            : windowsFromServer(
                rule.when.schedule.windows,
                draft?.rules.find((one) => one.ruleKey === rule.rule_id)
                  ?.windows,
              ),
        where: rule.targets.map((target) =>
          targetOf(target, person.id, household),
        ),
        how: HOW_OF_ARRIVAL[rule.arrival],
      }),
    ),
    targetChoices: [
      ...devices
        .filter((one) => !one.revoked)
        .map((one) => targetOfDevice(one, person.id, people))
        .filter(
          (one) =>
            one.targetKind === "own-device" ||
            one.targetKind === "household-device",
        )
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
}

export function createRouting(bridge: Bridge) {
  // The draft of a save that has not been answered, per person: its answer may
  // be lost while the server stored it.
  const sent = new Map<string, PersonRouting>();

  async function contextOf(personEmail: string): Promise<Context> {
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
  const storedQuietOf = async (personId: string) => {
    const value = (await readSetting(
      bridge,
      { type: "person", person: personId },
      QUIET_KEY,
    )) as { windows?: ServerWindow[] } | null | undefined;
    return value?.windows ?? [];
  };

  async function load(personEmail: string): Promise<PersonRouting> {
    const context = await contextOf(personEmail);
    const personId = context.person.id;
    const rules = (await allRules()).filter((rule) => ownedBy(rule, personId));
    const routing = routingOf(context, rules, await storedQuietOf(personId));
    sent.delete(personEmail);
    return routing;
  }

  async function save(
    personEmail: string,
    draft: PersonRouting,
    base: PersonRouting,
  ): Promise<PersonRouting> {
    const context = await contextOf(personEmail);
    const personId = context.person.id;
    const before = sent.get(personEmail);
    const fresh = await allRules();
    const owned = fresh.filter((rule) => ownedBy(rule, personId));
    const storedQuiet = await storedQuietOf(personId);
    // Both are merged before anything is written: a conflict stores nothing.
    const nextOwned = mergedRules(
      base.rules,
      draft.rules,
      owned,
      before?.rules,
      personId,
    );
    const nextQuiet = mergedWindows(
      base.quietWindows,
      draft.quietWindows,
      storedQuiet,
      before?.quietWindows,
    );

    sent.set(personEmail, structuredClone(draft));
    const rulesChanged = !same(nextOwned, owned);
    if (rulesChanged) {
      await writeSetting(bridge, { type: "household" }, RULES_KEY, [
        ...fresh.filter((rule) => !ownedBy(rule, personId)),
        ...nextOwned,
      ]);
    }
    // No reload: what was written is what the page shows as saved now, so a
    // link that is lost after the write cannot hide it.
    const saved = routingOf(context, nextOwned, nextQuiet, draft);
    if (!same(nextQuiet, joinedWindows(storedQuiet))) {
      try {
        await writeSetting(
          bridge,
          { type: "person", person: personId },
          QUIET_KEY,
          { windows: nextQuiet },
        );
      } catch (error) {
        if (!rulesChanged) throw error;
        // The rules are stored, and only the quiet hours stay pending.
        throw new PartialSaveError(
          error instanceof Error ? error.message : String(error),
          { ...saved, quietWindows: base.quietWindows },
          { ...saved, quietWindows: draft.quietWindows },
        );
      }
    }
    sent.delete(personEmail);
    return saved;
  }

  return {
    async listRoutingPeople(): Promise<RoutingPerson[]> {
      return (await listPeopleOnServer(bridge)).map((one) => ({
        // The server always gives one: only the set-up's own people have none.
        personId: one.id ?? "",
        personEmail: one.email,
        personName: one.name,
      }));
    },
    loadRouting: load,
    saveRouting: save,
  };
}
