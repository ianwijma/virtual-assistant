import { Avatar, EmptyLine, Row, SettingsGroup } from "@heem/ui";
import { FeaturePage, type PageProps } from "./FeaturePage";
import type { FeaturesInterface, HouseholdLists } from "./features";
import { useDraft } from "./useDraft";

function counted(count: number, one: string, many: string): string {
  return `${count} ${count === 1 ? one : many}`;
}

function entryWords(count: number): string {
  return count === 0 ? "No entries" : counted(count, "entry", "entries");
}

function listWords(listCount: number, entryCount: number): string {
  if (listCount === 0) return "No lists";
  return `${counted(listCount, "list", "lists")}, ${entryWords(entryCount).toLowerCase()}`;
}

/** The household's lists by name, a person's own lists as a number. */
export function ListsView({ household }: { household: HouseholdLists }) {
  return (
    <>
      <SettingsGroup
        heading="Household"
        sentence="The lists everybody at home shares."
      >
        {household.lists.length === 0 ? (
          <EmptyLine>No lists</EmptyLine>
        ) : (
          household.lists.map((list) => (
            <Row
              key={list.listKey}
              title={list.name}
              wrapTitle
              end={
                <span className="type-body text-text-2">
                  {entryWords(list.entryCount)}
                </span>
              }
            />
          ))
        )}
      </SettingsGroup>
      <SettingsGroup heading="People">
        {household.people.map((person) => (
          <Row
            key={person.personKey}
            leading={
              <Avatar name={person.personName}>
                {person.personName.slice(0, 1).toUpperCase()}
              </Avatar>
            }
            title={person.personName}
            description={listWords(person.listCount, person.entryCount)}
          />
        ))}
      </SettingsGroup>
    </>
  );
}

export function ListsPage({ features }: PageProps<FeaturesInterface>) {
  // Nothing is changed here, so there is nothing to save.
  const state = useDraft(
    () => features.loadLists(),
    async (household) => household,
  );
  return (
    <FeaturePage
      path={["Lists"]}
      title="Lists"
      sentence="How many lists there are. What is on a list is never shown here."
      state={state}
    >
      {(household) => <ListsView household={household} />}
    </FeaturePage>
  );
}
