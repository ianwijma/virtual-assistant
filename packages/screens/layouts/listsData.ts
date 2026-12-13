import type { DevicePerson, HouseholdList } from "@heem/bridge";

/** One list or note of a group (`/lists/household` and `/lists/private`). */
export type ListRowData = {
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

/** One line of any list, for the long list (`/lists/long_rows`). */
export type LongRowData = {
  title: string;
  description: string;
};

export type ListsData = {
  people: PersonData[];
  lists: {
    household: ListRowData[];
    private: ListRowData[];
    long_rows: LongRowData[];
  };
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
  const longRows: LongRowData[] = [];
  for (const list of lists) {
    for (const line of list.lines) {
      longRows.push({ title: line.item_text, description: list.list_name });
    }
  }
  return {
    people: [...people],
    lists: {
      household: lists.filter((list) => list.owner === undefined).map(rowOf),
      private: lists.filter((list) => list.owner !== undefined).map(rowOf),
      long_rows: longRows,
    },
  };
}
