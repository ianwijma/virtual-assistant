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
 * The entries of the wide list column, in the two sections "Household" and
 * "Private". A household row ends with the household's avatars, a private
 * one with a lock.
 */
export function columnGroups(
  lists: readonly HouseholdList[],
  household: readonly PersonData[],
  isWaiting: IsWaiting,
): ListColumnGroup[] {
  const model = listsDataModel(lists, household, isWaiting);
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
      end: row.is_private ? (
        <Icon icon={Lock} small label="Private" />
      ) : (
        <AvatarStack>
          {household.slice(0, shownPeople).map((person, index) => (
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
    { id: "private", label: "Private", items: rows(model.lists.private) },
  ].filter((group) => group.items.length > 0);
}
