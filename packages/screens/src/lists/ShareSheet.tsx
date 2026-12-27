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
import { useEffect, useRef, useState } from "react";
import type { PersonData } from "../../layouts";
import { requestSave, SAVE_WAIT_MS } from "../saving/useFormSave";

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

/** A choice that is asked of home. */
type Wish = {
  access: Access;
  /**
   * What the device's copy may still say until it has this choice: what was kept, and
   * the earlier choices that are on their way.
   */
  through: Access[];
  /** Home said yes. The copy may need longer to follow. */
  saved: boolean;
};

const after = (wait: number) =>
  new Promise<void>((resolve) => setTimeout(resolve, wait));

/** The same without these keys. */
function without<Value>(
  record: Record<string, Value>,
  entries: readonly (readonly [string, ...unknown[]])[],
): Record<string, Value> {
  const gone = new Set(entries.map(([key]) => key));
  return Object.fromEntries(
    Object.entries(record).filter(([key]) => !gone.has(key)),
  );
}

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
  // The choices that home has not answered, or that the copy does not have yet.
  const [wishes, setWishes] = useState<Record<string, Wish>>({});
  // The choices that did not come true, as far as is known.
  const [missed, setMissed] = useState<Record<string, Access>>({});
  const [toHousehold, setToHousehold] = useState(false);
  const [householdFailed, setHouseholdFailed] = useState(false);
  // The last press per person whose answer is awaited: an answer counts for its own.
  const newest = useRef<Record<string, Wish>>({});
  const openId = list?.list_id;
  // Another list starts afresh.
  useEffect(() => {
    newest.current = {};
    setWishes({});
    setMissed({});
    setToHousehold(false);
    setHouseholdFailed(false);
  }, [openId]);
  // No answer comes any more: what is kept shows, until home says more. What home
  // said yes to stays.
  useEffect(() => {
    if (connected) return;
    const lost = Object.entries(newest.current);
    newest.current = {};
    setWishes((now) => without(now, lost));
    setMissed((now) => ({
      ...now,
      ...Object.fromEntries(lost.map(([id, { access }]) => [id, access])),
    }));
  }, [connected]);

  if (!shown) return null;
  const keptOf = (personId: string): Access => {
    const share = shown.shared_with.find((one) => one.person_id === personId);
    if (!share) return undefined;
    return share.may_change ? "change" : "look";
  };
  const accessOf = (personId: string): Access => {
    const wish = wishes[personId];
    return wish ? wish.access : keptOf(personId);
  };
  // A wish ends when the copy has it, or says something newer than all it could still
  // say on the way there.
  const answered = Object.entries(wishes).filter(([personId, wish]) => {
    const kept = keptOf(personId);
    return (wish.saved && kept === wish.access) || !wish.through.includes(kept);
  });
  if (answered.length > 0) setWishes(without(wishes, answered));
  const failed =
    householdFailed ||
    Object.entries(missed).some(([id, access]) => keptOf(id) !== access);

  const choose = async (personId: string, access: Access) => {
    const earlier = wishes[personId];
    const through = earlier
      ? [...earlier.through, earlier.access]
      : [keptOf(personId)];
    const wish: Wish = { access, through, saved: false };
    newest.current[personId] = wish;
    setHouseholdFailed(false);
    setMissed((now) => without(now, [[personId]]));
    setWishes((now) => ({ ...now, [personId]: wish }));
    const about = { list_id: shown.list_id, person_id: personId };
    const request = (
      access
        ? bridge.request("lists.share", {
            ...about,
            may_change: access === "change",
          })
        : bridge.request("lists.end_share", about)
    ).then(
      (reply) => reply.type === "enrolment.done",
      () => false,
    );
    const limit = after(SAVE_WAIT_MS).then(() => false);
    const saved = await Promise.race([request, limit]);
    // Pressed again since, or the connection went: this answer says nothing now.
    if (newest.current[personId] !== wish) return;
    delete newest.current[personId];
    if (saved) {
      // It is so at home: the switch waits for the device's own copy to say it.
      setWishes((now) =>
        now[personId] === wish
          ? { ...now, [personId]: { ...wish, saved } }
          : now,
      );
    } else {
      setWishes((now) => without(now, [[personId]]));
      setMissed((now) => ({ ...now, [personId]: access }));
    }
  };

  // The sheet closes only once the core says that the list is the household's.
  const shareWithHousehold = async () => {
    setHouseholdFailed(false);
    setToHousehold(true);
    const saved = await Promise.race([
      requestSave(bridge, "device_copy.list_share", { list_id: shown.list_id }),
      after(SAVE_WAIT_MS).then(() => false),
    ]);
    setToHousehold(false);
    if (saved) onClose();
    else setHouseholdFailed(true);
  };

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
                aria-label={`${name}, ${words[access].toLowerCase()}`}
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
