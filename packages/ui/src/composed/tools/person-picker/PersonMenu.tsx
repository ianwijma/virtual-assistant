import { UserCircle } from "@heem/assets/icons";
import { type CSSProperties, useState } from "react";
import { Avatar } from "../../../core/avatar/Avatar";
import { Icon } from "../../../core/icon/Icon";
import {
  Menu,
  MenuHeading,
  MenuItem,
  type MenuProps,
  MenuSeparator,
} from "../../../core/menu/Menu";
import { cx } from "../../../core/shared/hooks";
import type { PickerChoice } from "./person-picker";

const fade =
  "linear-gradient(to bottom, #000 calc(100% - var(--control-h) * .6), transparent)";
const fadeStyle: CSSProperties = { WebkitMaskImage: fade, maskImage: fade };

export type PersonMenuProps = Omit<
  MenuProps,
  "label" | "labelledBy" | "narrow" | "scrollable" | "children"
> & {
  /** Everybody, with the signed-in person marked by `signedIn` or `signedInId`. */
  people: PickerChoice[];
  /** The person who is signed in: ticked. */
  signedInId?: string;
  /** Guests are allowed: "A guest" is the last item, after a divider. */
  guest?: boolean;
  /** A long list: it scrolls inside after five and a half items, the guest stays. */
  scrolls?: boolean;
  /** The head of the menu; `false` leaves it out. */
  heading?: string | false;
  /** As wide as its place, where a part of the screen sets the width. */
  fill?: boolean;
  /** A person was chosen: the passcode is asked next. */
  onChoosePerson?: (personId: string) => void;
  onChooseGuest?: () => void;
};

/**
 * The menu form of the person picker, as the person at the foot of the side
 * bar opens it: "Switch person", the people with small avatars and a tick on
 * the one signed in, then a guest. It changes which person's profile the
 * device shows, never who the assistant takes the speaker to be.
 */
export function PersonMenu({
  people,
  signedInId,
  guest,
  scrolls,
  heading = "Switch person",
  fill,
  onChoosePerson,
  onChooseGuest,
  className,
  ...rest
}: PersonMenuProps) {
  const [atEnd, setAtEnd] = useState(false);
  const items = people.map((person) => (
    <MenuItem
      key={person.id}
      // The person's accent gives the item's soft ground.
      className={cx(person.accentClass, "gap-3")}
      chosen={person.id === signedInId}
      onSelect={() => onChoosePerson?.(person.id)}
    >
      <Avatar size={24} photo={person.photo}>
        {person.initial}
      </Avatar>
      <span className="min-w-[0] flex-1 overflow-hidden text-ellipsis">
        {person.name}
      </span>
    </MenuItem>
  ));

  return (
    <Menu
      label={heading || "Switch person"}
      narrow
      className={cx(!fill && "max-w-[280px] min-w-[220px]", className)}
      {...rest}
    >
      {heading ? <MenuHeading>{heading}</MenuHeading> : null}
      {scrolls ? (
        <div
          role="none"
          // The menu focuses without scrolling: keep the focused person in view.
          onFocus={(event) => event.target.scrollIntoView({ block: "nearest" })}
          onScroll={(event) => {
            const list = event.currentTarget;
            setAtEnd(
              list.scrollHeight - list.scrollTop - list.clientHeight <= 1,
            );
          }}
          style={atEnd ? undefined : fadeStyle}
          className="max-h-[calc(var(--control-h)*5.5)] overflow-y-auto overscroll-contain [&::-webkit-scrollbar]:hidden [scrollbar-width:none]"
        >
          {items}
        </div>
      ) : (
        items
      )}
      {guest ? (
        <>
          <MenuSeparator />
          <MenuItem className="gap-3" onSelect={onChooseGuest}>
            <Avatar
              size={24}
              className="[--accent-soft:var(--control)] [--accent-text:var(--text-2)] [--accent:var(--text-2)]"
            >
              <Icon icon={UserCircle} small />
            </Avatar>
            <span className="min-w-[0] flex-1 overflow-hidden text-ellipsis">
              A guest
            </span>
          </MenuItem>
        </>
      ) : null}
    </Menu>
  );
}
