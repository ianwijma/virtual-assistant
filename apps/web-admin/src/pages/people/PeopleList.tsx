import { Plus } from "@heem/assets/icons";
import { Avatar, Button, EmptyLine, Label, List, Row } from "@heem/ui";
import type { PersonEntry } from "./api";

export type PeopleListProps = {
  people: PersonEntry[];
  removed: PersonEntry[];
  /** The photo address of each person who has one, by person id. */
  photos?: Record<string, string>;
  chosen?: string;
  onChoose: (person: string) => void;
  onInvite: () => void;
};

function PersonRow(props: {
  entry: PersonEntry;
  photo?: string;
  chosen: boolean;
  onChoose: (person: string) => void;
}) {
  const { entry, photo, chosen, onChoose } = props;
  return (
    <Row
      leading={
        <Avatar name={entry.name} photo={photo}>
          {entry.name.slice(0, 1).toUpperCase()}
        </Avatar>
      }
      title={entry.name}
      description={entry.role === "admin" ? "Admin" : "Member"}
      selected={chosen}
      onClick={() => onChoose(entry.id)}
    />
  );
}

/**
 * The people of the household, for the Frame's list column (the Frame draws
 * the heading). Removed people sit in a group below.
 */
export function PeopleList(props: PeopleListProps) {
  const { people, removed, photos = {}, chosen, onChoose, onInvite } = props;
  return (
    <>
      <div className="flex min-h-[0] flex-1 flex-col gap-2 overflow-auto">
        {people.length === 0 ? (
          <EmptyLine>No people yet.</EmptyLine>
        ) : (
          <List className="flex-none">
            {people.map((entry) => (
              <PersonRow
                key={entry.id}
                entry={entry}
                photo={photos[entry.id]}
                chosen={entry.id === chosen}
                onChoose={onChoose}
              />
            ))}
          </List>
        )}
        {/* Provisional: removed people are listed in a group below (Q1). */}
        {removed.length > 0 ? (
          <div className="flex flex-col">
            <Label>Removed</Label>
            <List>
              {removed.map((entry) => (
                <PersonRow
                  key={entry.id}
                  entry={entry}
                  photo={photos[entry.id]}
                  chosen={entry.id === chosen}
                  onChoose={onChoose}
                />
              ))}
            </List>
          </div>
        ) : null}
      </div>
      <Button
        kind="quiet"
        icon={<Plus />}
        className="self-start"
        onClick={onInvite}
      >
        Invite a person
      </Button>
    </>
  );
}
