import type { DevicePerson, HouseholdList } from "@heem/bridge";

/** One list or note of a group (`/lists/household` and `/lists/private`). */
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
};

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
    private: ListRowData[];
  };
  /** One line, "No lists yet.", while there are no lists; none otherwise. */
  empty_line: { text: string }[];
};

/** The accent class of a person, from the accent setting the device holds. */
function accentClassOf(accent: unknown): string {
  const name =
    typeof accent === "string"
      ? accent
      : accent && typeof accent === "object"
        ? ((accent as Record<string, unknown>).accent_name ??
          (accent as Record<string, unknown>).name)
        : undefined;
  return typeof name === "string" && /^[a-z-]+$/.test(name)
    ? `accent-${name}`
    : "";
}

/** The people of the household for the avatars. `photos` holds data addresses by person. */
export function peopleData(
  people: readonly DevicePerson[],
  photos: Readonly<Record<string, string>> = {},
): PersonData[] {
  return people
    .filter((person) => person.name)
    .map((person) => ({
      name: person.name ?? "",
      accentClass: accentClassOf(person.accent),
      photo: photos[person.person_id] ?? "",
    }));
}

function rowOf(list: HouseholdList): ListRowData {
  const base = {
    list_id: list.list_id,
    kind: list.list_kind === "note" ? "note" : "checklist",
    title: list.list_name,
    is_private: list.owner !== undefined,
    changed: "",
  };
  if (list.list_kind === "note") {
    return {
      ...base,
      summary: "",
      text: list.lines.map((line) => line.item_text).join(", "),
    };
  }
  const left = list.lines.filter((line) => !line.ticked).length;
  return { ...base, summary: `${left} left of ${list.lines.length}`, text: "" };
}

/** Maps what `device_copy.lists` holds to the data model of the lists layout. */
export function listsDataModel(
  lists: readonly HouseholdList[],
  people: readonly PersonData[] = [],
): ListsData {
  return {
    people: [...people],
    lists: {
      household: lists.filter((list) => list.owner === undefined).map(rowOf),
      private: lists.filter((list) => list.owner !== undefined).map(rowOf),
    },
    empty_line: lists.length === 0 ? [{ text: "No lists yet." }] : [],
  };
}
