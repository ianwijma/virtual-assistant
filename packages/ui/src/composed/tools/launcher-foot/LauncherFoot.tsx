import { CloudSlash } from "@heem/assets/icons";
import type { HTMLAttributes } from "react";
import { Avatar } from "../../../core/avatar/Avatar";
import { Chip } from "../../../core/chip/Chip";
import { Icon } from "../../../core/icon/Icon";
import { Hint } from "../../../core/key/Key";
import { cx } from "../../../core/shared/hooks";
import type { FootHint } from "./launcher-foot";

/** The signed-in person: an avatar in their own accent, and the name. */
export type FootPerson = {
  name: string;
  /** The letter in the avatar. */
  initial: string;
  /** The person's accent class, such as `accent-tide`. */
  accentClass: string;
};

export type LauncherFootProps = Omit<
  HTMLAttributes<HTMLDivElement>,
  "title"
> & {
  person: FootPerson;
  /** The hints of the view that is open, the most important first. */
  hints: FootHint[];
  /** The changes waiting to send, shown while home cannot be reached. */
  waitingCount?: number;
  /** Opens the account switch. */
  onOpenAccount?: () => void;
};

/**
 * The bottom bar of the desktop launcher: the person at the start, the key
 * hints at the end. No ground of its own, only a hairline above it.
 * A long name is cut first; hints that do not fit drop from the end (the line
 * wraps and the second line is clipped).
 */
export function LauncherFoot({
  person,
  hints,
  waitingCount,
  onOpenAccount,
  className,
  ...rest
}: LauncherFootProps) {
  return (
    <div
      className={cx(
        "flex min-h-control flex-none items-center gap-3 border-0 border-line border-t border-solid px-pad",
        className,
      )}
      {...rest}
    >
      <button
        type="button"
        onClick={onOpenAccount}
        className={cx(
          "-ml-1 inline-flex h-control-sm max-w-[45%] min-w-[0] flex-[0_1_auto] cursor-pointer select-none items-center gap-2",
          "rounded-full border-0 bg-transparent py-[0px] pr-2 pl-[2px] text-text",
          "type-label [font-weight:600]",
          "transition-[scale,background-color,outline-color] duration-fast ease-[var(--spring),var(--ease),var(--ease)]",
          "hover:bg-control-hover active:scale-[0.97] active:bg-[color-mix(in_srgb,var(--text)_16%,transparent)]",
          "motion-reduce:active:scale-[1] in-[.reduced-motion]:active:scale-[1]",
          "outline-solid outline-transparent outline-focus outline-offset-focus focus-visible:outline-accent",
        )}
      >
        <Avatar size={24} className={person.accentClass}>
          {person.initial}
        </Avatar>
        <span className="min-w-[0] overflow-hidden text-ellipsis whitespace-nowrap">
          {person.name}
        </span>
      </button>
      {waitingCount ? (
        <Chip kind="warning" className="flex-none">
          <Icon icon={CloudSlash} small />
          <span className="[font-weight:700]! tracking-[0]! text-text tabular-nums">
            {waitingCount}
          </span>
          waiting
        </Chip>
      ) : null}
      <div className="flex h-5 min-w-[0] flex-[1_1_0] flex-wrap content-start justify-end gap-4 overflow-hidden">
        {hints.map((hint) => (
          <Hint key={hint.label} keys={hint.keys}>
            {hint.label}
          </Hint>
        ))}
      </div>
    </div>
  );
}
