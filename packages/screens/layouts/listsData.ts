import type { DevicePerson, HouseholdList } from "@heem/bridge";
import { accentClassOf } from "@heem/ui";

/** One list or note of a group (`/lists/household`, `/lists/shared` and `/lists/private`). */
export type ListRowData = {
  /** The id the row's actions name. */
  list_id: string;
  /** `checklist` or `note`. */
  kind: string;
  title: string;
  summary: string;
  text: string;
  changed: string;
  is_private: boolean;
  /** Who a private list is shared with, or who shares it. Empty: nobody. */
  people: PersonData[];
  /** The list or one of its items waits to be sent. */
  waiting: boolean;
};

/** Whether a marked change is about a record whose key passes the test. */
export type IsWaiting = (
  recordKeyTest: (recordKey: string) => boolean,
) => boolean;

/** One person of the household, drawn as an avatar (`/people`). */
export type PersonData = {
  name: string;
  accentClass: string;
  photo: string;
};

export type ListsData = {
  people: PersonData[];
  lists: {
    household: ListRowData[];
    /** What others share with the person. */
    shared: ListRowData[];
    private: ListRowData[];
  };
  /** One line, "No lists yet.", while there are no lists; none otherwise. */
  empty_line: { text: string }[];
};

/** The people of the household for the avatars. `photos` holds data addresses by person. */
export function peopleData(
  people: readonly DevicePerson[],
  photos: Readonly<Record<string, string>> = {},
): PersonData[] {
  // A person with no name set still has an avatar: the accent ring, no initial.
  return people.map((person) => ({
    name: person.name ?? "",
    accentClass: accentClassOf(person.accent),
    photo: photos[person.person_id] ?? "",
  }));
}

/** The same people by their id, to find who added a line. */
export function peopleById(
  people: readonly DevicePerson[],
  photos: Readonly<Record<string, string>> = {},
): Record<string, PersonData> {
  const byId: Record<string, PersonData> = {};
  for (const person of people) {
    byId[person.person_id] = {
      name: person.name ?? "",
      accentClass: accentClassOf(person.accent),
      photo: photos[person.person_id] ?? "",
    };
  }
  return byId;
}

/** The people to draw on a private list's row, as far as they are known. */
function peopleOf(
  list: HouseholdList,
  byId: Readonly<Record<string, PersonData>>,
): PersonData[] {
  const ids = list.shared_by_owner
    ? [list.owner ?? ""]
    : list.shared_with.map((share) => share.person_id);
  return ids.flatMap((id) => byId[id] ?? []);
}

function rowOf(
  list: HouseholdList,
  isWaiting: IsWaiting,
  byId: Readonly<Record<string, PersonData>>,
): ListRowData {
  const key = `list:${list.list_id}`;
  const people = peopleOf(list, byId);
  // Somebody else's list says whose it is before what is on it.
  const owner = list.shared_by_owner ? people[0]?.name : undefined;
  const led = (words: string) => [owner, words].filter(Boolean).join(" · ");
  const base = {
    list_id: list.list_id,
    waiting: isWaiting(
      (recordKey) => recordKey === key || recordKey.startsWith(`${key}/`),
    ),
    kind: list.list_kind === "note" ? "note" : "checklist",
    title: list.list_name,
    is_private: list.owner !== undefined,
    people,
    changed: "",
  };
  if (list.list_kind === "note") {
    return {
      ...base,
      summary: "",
      text: led(list.lines.map((line) => line.item_text).join(" · ")),
    };
  }
  const total = list.lines.length;
  const left = list.lines.filter((line) => !line.ticked).length;
  // Nothing ticked yet: the count of items, not what is left of them.
  const summary =
    left === total
      ? `${total} ${total === 1 ? "item" : "items"}`
      : `${left} left of ${total}`;
  return { ...base, summary: led(summary), text: "" };
}

/**
 * Maps what `device_copy.lists` holds to the data model of the lists layout. `byId`
 * holds the same people by id, for who has a private list.
 */
export function listsDataModel(
  lists: readonly HouseholdList[],
  people: readonly PersonData[] = [],
  isWaiting: IsWaiting = () => false,
  byId: Readonly<Record<string, PersonData>> = {},
): ListsData {
  const row = (list: HouseholdList) => rowOf(list, isWaiting, byId);
  const owned = lists.filter((list) => list.owner !== undefined);
  return {
    people: [...people],
    lists: {
      household: lists.filter((list) => list.owner === undefined).map(row),
      shared: owned.filter((list) => list.shared_by_owner).map(row),
      private: owned.filter((list) => !list.shared_by_owner).map(row),
    },
    empty_line: lists.length === 0 ? [{ text: "No lists yet." }] : [],
  };
}
