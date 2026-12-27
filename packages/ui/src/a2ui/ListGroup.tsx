import { ListChecks, Lock, PencilSimple, Plus } from "@heem/assets/icons";
import { WaitingToSendMark } from "../composed/conversation/quiet-states/QuietStates";
import { Avatar, AvatarStack } from "../core/avatar/Avatar";
import { Button } from "../core/button/Button";
import { Icon } from "../core/icon/Icon";
import { List, Row, RowEnd } from "../core/row/Row";
import { Glass } from "../core/surface/Surface";
import { useHold } from "./hold";

/** A person of the household, as an avatar. */
export type ListGroupPerson = {
  name: string;
  /** The class of their accent, such as `accent-tide`. */
  accentClass?: string;
  /** The address of their photo, when they have one. */
  photo?: string;
};

/** One list or note in a group. */
export type ListGroupRow = {
  /** The id the actions name. */
  list_id?: string;
  /** `checklist` or `note`. */
  kind: string;
  title: string;
  /** The second line of a checklist, such as "3 left of 8". */
  summary?: string;
  /** The first words of a note. */
  text?: string;
  /** Who changed a note and when. */
  changed?: string;
  /** Private to one person: a lock instead of the avatars. */
  is_private?: boolean;
  /**
   * The people of this row alone, in place of the group's and of the lock: who a
   * private list is shared with, or who shares it.
   */
  people?: readonly ListGroupPerson[];
  /** A change of the list waits to be sent: the mark is the second line. */
  waiting?: boolean;
};

export type ListGroupViewProps = {
  /** The small label above the group, such as "Household". */
  heading: string;
  rows: readonly ListGroupRow[];
  /** Shown at the end of a shared row. Private rows show a lock instead. */
  people?: readonly ListGroupPerson[];
  /** A touch on a row: opens that list. */
  onOpen?: (listId: string) => void;
  /** A hold on a row: its menu. */
  onHold?: (listId: string) => void;
};

const shownPeople = 3;

function initialOf(name: string) {
  return name.trim().charAt(0).toUpperCase();
}

/**
 * Lists and notes in one glass block with hairlines between them. A shared
 * row ends with the household's avatars, a private one with a lock. An empty
 * group draws nothing.
 */
export function ListGroupView({
  heading,
  rows,
  people = [],
  onOpen,
  onHold,
}: ListGroupViewProps) {
  if (rows.length === 0) return null;
  return (
    <section className="flex flex-col gap-2">
      <h2 className="type-caption m-[0] px-2 font-normal tracking-[.04em] text-text-2 uppercase">
        {heading}
      </h2>
      <Glass className="overflow-hidden rounded-lg">
        <List kind="plain">
          {rows.map((row, index) => (
            <ListGroupLine
              key={row.list_id ?? index}
              row={row}
              people={people}
              onOpen={onOpen}
              onHold={onHold}
            />
          ))}
        </List>
      </Glass>
    </section>
  );
}

function ListGroupLine({
  row,
  people,
  onOpen,
  onHold,
}: {
  row: ListGroupRow;
  people: readonly ListGroupPerson[];
  onOpen?: (listId: string) => void;
  onHold?: (listId: string) => void;
}) {
  const id = row.list_id;
  const own = row.people?.length ? row.people : undefined;
  const hold = useHold(id && onHold ? () => onHold(id) : undefined);
  return (
    <div data-list-id={id} {...hold.props}>
      <Row
        leading={
          <Icon icon={row.kind === "note" ? PencilSimple : ListChecks} />
        }
        title={row.title}
        description={
          row.waiting ? (
            <WaitingToSendMark />
          ) : row.kind === "note" ? (
            row.changed || row.text
          ) : (
            row.summary
          )
        }
        onClick={
          id && onOpen
            ? () => {
                if (!hold.wasHeld()) onOpen(id);
              }
            : undefined
        }
        end={
          row.is_private && !own ? (
            <RowEnd>
              <Icon icon={Lock} small label="Private" />
            </RowEnd>
          ) : own || people.length > 0 ? (
            <RowEnd>
              <AvatarStack>
                {(own ?? people).slice(0, shownPeople).map((person, index) => (
                  <Avatar
                    key={index}
                    size={24}
                    name={person.name}
                    photo={person.photo}
                    className={person.accentClass}
                  >
                    {initialOf(person.name)}
                  </Avatar>
                ))}
              </AvatarStack>
            </RowEnd>
          ) : undefined
        }
      />
    </div>
  );
}

export type NewRowViewProps = {
  /** The words, such as "New list". */
  label: string;
  /** Without it the row is not drawn: the action is off. */
  onPress?: () => void;
};

/** The "+ New list" row under the groups: quiet, full width, one line. */
export function NewRowView({ label, onPress }: NewRowViewProps) {
  if (!onPress) return null;
  return (
    <Button
      kind="quiet"
      block
      icon={<Icon icon={Plus} />}
      onClick={onPress}
      className="rounded-full! border-line! bg-[color-mix(in_srgb,var(--control)_55%,transparent)]! font-normal"
    >
      {label}
    </Button>
  );
}
