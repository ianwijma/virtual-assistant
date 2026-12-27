import { ListChecks, Lock, PencilSimple } from "@heem/assets/icons";
import type { HouseholdList } from "@heem/bridge";
import {
  Avatar,
  AvatarStack,
  Icon,
  IconBox,
  type ListColumnGroup,
} from "@heem/ui";
import { listsDataModel, type PersonData } from "../../layouts";
import type { IsWaiting } from "../../layouts/listsData";

const shownPeople = 3;

/**
 * The entries of the wide list column, in the sections "Household", "Shared
 * with you" and "Private". A household row ends with the household's avatars,
 * one that somebody shares with theirs, and a private one with those of who has
 * it, or a lock.
 */
export function columnGroups(
  lists: readonly HouseholdList[],
  household: readonly PersonData[],
  isWaiting: IsWaiting,
  byId: Readonly<Record<string, PersonData>>,
): ListColumnGroup[] {
  const model = listsDataModel(lists, household, isWaiting, byId);
  const rows = (entries: typeof model.lists.household) =>
    entries.map((row) => ({
      id: row.list_id,
      title: row.title,
      description: row.kind === "note" ? row.text : row.summary,
      waiting: row.waiting,
      lead: (
        <IconBox>
          <Icon icon={row.kind === "note" ? PencilSimple : ListChecks} />
        </IconBox>
      ),
      end:
        row.is_private && row.people.length === 0 ? (
          <Icon icon={Lock} small label="Private" />
        ) : (
          <AvatarStack>
            {(row.is_private ? row.people : household)
              .slice(0, shownPeople)
              .map((person, index) => (
                <Avatar
                  key={index}
                  size={24}
                  name={person.name}
                  photo={person.photo}
                  className={person.accentClass}
                >
                  {person.name.trim().charAt(0).toUpperCase()}
                </Avatar>
              ))}
          </AvatarStack>
        ),
    }));
  return [
    { id: "household", label: "Household", items: rows(model.lists.household) },
    { id: "shared", label: "Shared with you", items: rows(model.lists.shared) },
    { id: "private", label: "Private", items: rows(model.lists.private) },
  ].filter((group) => group.items.length > 0);
}
