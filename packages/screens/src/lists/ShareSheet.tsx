import { CaretDown, UsersThree } from "@heem/assets/icons";
import type { Bridge, HouseholdList } from "@heem/bridge";
import {
  Avatar,
  Banner,
  EmptyLine,
  Icon,
  MenuButton,
  MenuItem,
  Setting,
  Sheet,
  SheetLayer,
  Toggle,
} from "@heem/ui";
import { useEffect, useState } from "react";
import type { PersonData } from "../../layouts";
import { requestSave } from "../saving/useFormSave";

export type ShareSheetProps = {
  bridge: Bridge;
  /** The private list; none keeps the sheet closed. */
  list: HouseholdList | undefined;
  /** The people of the household, by id. */
  people: Readonly<Record<string, PersonData>>;
  /** Whether the page reaches home. Without it nothing can be shared or ended. */
  connected: boolean;
  onClose: () => void;
};

/** What a person may do with the list; none: they do not have it. */
type Access = "look" | "change" | undefined;

const words = { look: "Can look", change: "Can change" };

/** The name of a person, also of one who has given none. */
export const nameOf = (person: PersonData | undefined) =>
  person?.name.trim() || "Somebody";

/**
 * Who a private list is shared with: a switch per person that works at once, and
 * under the name of who has it what they may do. The whole household is last.
 */
export function ShareSheet({
  bridge,
  list,
  people,
  connected,
  onClose,
}: ShareSheetProps) {
  // The last list stays drawn while the sheet closes.
  const [shown, setShown] = useState(list);
  if (list && list !== shown) setShown(list);
  // What was chosen and the device's own copy does not say yet.
  const [chosen, setChosen] = useState<Record<string, Access | "none">>({});
  const [failed, setFailed] = useState(false);
  const [toHousehold, setToHousehold] = useState(false);
  const openId = list?.list_id;
  // Another list starts afresh.
  useEffect(() => {
    setChosen({});
    setFailed(false);
    setToHousehold(false);
  }, [openId]);

  if (!shown) return null;
  const saved = (personId: string): Access => {
    const share = shown.shared_with.find((one) => one.person_id === personId);
    if (!share) return undefined;
    return share.may_change ? "change" : "look";
  };
  const accessOf = (personId: string): Access => {
    const waiting = chosen[personId];
    if (waiting === undefined) return saved(personId);
    return waiting === "none" ? undefined : waiting;
  };

  const choose = async (personId: string, access: Access) => {
    setFailed(false);
    setChosen((now) => ({ ...now, [personId]: access ?? "none" }));
    const about = { list_id: shown.list_id, person_id: personId };
    const reply = await (access
      ? bridge.request("lists.share", {
          ...about,
          may_change: access === "change",
        })
      : bridge.request("lists.end_share", about)
    ).catch(() => undefined);
    if (reply?.type === "enrolment.done") return;
    // Not saved: the switch goes back to what stands.
    setFailed(true);
    setChosen(({ [personId]: _gone, ...others }) => others);
  };

  // The sheet closes only once the core says that the list is the household's.
  const shareWithHousehold = async () => {
    setFailed(false);
    setToHousehold(true);
    const saved = await requestSave(bridge, "device_copy.list_share", {
      list_id: shown.list_id,
    });
    setToHousehold(false);
    if (saved) onClose();
    else setFailed(true);
  };

  // Once the device's own copy says what was chosen, that copy leads again.
  const settled = Object.entries(chosen).filter(
    ([personId, access]) => (saved(personId) ?? "none") === access,
  );
  if (settled.length > 0) {
    const waiting = { ...chosen };
    for (const [personId] of settled) delete waiting[personId];
    setChosen(waiting);
  }

  const others = Object.entries(people).filter(([id]) => id !== shown.owner);
  return (
    <SheetLayer open={list !== undefined} onDismiss={onClose}>
      <Sheet title={`Share “${shown.list_name}”`} onClose={onClose}>
        {connected ? null : (
          <Banner kind="warning">
            Home cannot be reached. Sharing works again when it is back.
          </Banner>
        )}
        {failed && connected ? (
          <Banner kind="error">That was not saved. Try again.</Banner>
        ) : null}
        <div>
          {others.length === 0 ? (
            <EmptyLine className="p-[0]! pb-3!">
              Nobody else is in the household yet.
            </EmptyLine>
          ) : null}
          {others.map(([id, person]) => (
            <PersonLine
              key={id}
              person={person}
              access={accessOf(id)}
              disabled={!connected}
              onChoose={(access) => void choose(id, access)}
            />
          ))}
          <Setting
            className="px-[0]!"
            leading={<Icon icon={UsersThree} />}
            title="Share with the household"
            description="Everyone, also on the shared devices"
            disabled={!connected}
          >
            <Toggle
              aria-label="Share with the household"
              checked={toHousehold}
              disabled={!connected}
              onCheckedChange={(on) => {
                if (on) void shareWithHousehold();
              }}
            />
          </Setting>
        </div>
      </Sheet>
    </SheetLayer>
  );
}

/** One person: their switch, and while they have the list what they may do. */
function PersonLine({
  person,
  access,
  disabled,
  onChoose,
}: {
  person: PersonData;
  access: Access;
  disabled: boolean;
  onChoose: (access: Access) => void;
}) {
  const name = nameOf(person);
  return (
    <Setting
      className="px-[0]!"
      leading={
        <Avatar
          size={24}
          name={name}
          photo={person.photo}
          className={person.accentClass}
        >
          {person.name.trim().charAt(0).toUpperCase()}
        </Avatar>
      }
      title={name}
      disabled={disabled}
      description={
        access === undefined ? undefined : disabled ? (
          words[access]
        ) : (
          <MenuButton
            label={`What ${name} may do`}
            // Glass on glass has no blur: the names under it would show through.
            className="[&_[role=menu]]:bg-glass-solid!"
            trigger={(props) => (
              <button
                type="button"
                className="type-label flex cursor-pointer items-center gap-1 rounded-sm border-0 bg-transparent p-[0] text-accent-text outline-solid outline-transparent outline-focus outline-offset-focus focus-visible:outline-accent"
                {...props}
              >
                {words[access]}
                <Icon icon={CaretDown} small />
              </button>
            )}
          >
            {(["change", "look"] as const).map((one) => (
              <MenuItem
                key={one}
                chosen={one === access}
                onSelect={() => {
                  if (one !== access) onChoose(one);
                }}
              >
                {words[one]}
              </MenuItem>
            ))}
          </MenuButton>
        )
      }
    >
      <Toggle
        aria-label={`Share with ${name}`}
        checked={access !== undefined}
        disabled={disabled}
        onCheckedChange={(on) => onChoose(on ? "change" : undefined)}
      />
    </Setting>
  );
}
