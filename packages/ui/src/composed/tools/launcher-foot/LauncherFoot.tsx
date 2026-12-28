import { CloudSlash } from "@heem/assets/icons";
import { type HTMLAttributes, useLayoutEffect, useRef, useState } from "react";
import { Avatar } from "../../../core/avatar/Avatar";
import { Chip } from "../../../core/chip/Chip";
import { Icon } from "../../../core/icon/Icon";
import { Hint } from "../../../core/key/Key";
import { cx } from "../../../core/shared/hooks";
import {
  type HeemVersions,
  VersionLine,
} from "../../frames/version-line/VersionLine";
import { type FootHint, hintsThatFit } from "./launcher-foot";

/** The least of the name's text, in pixels, kept before any hint drops. */
const nameMinimumText = 36;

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
  /** The version, after the person. */
  version?: HeemVersions;
  /** Opens the account switch. */
  onOpenAccount?: () => void;
};

/**
 * The bottom bar of the desktop launcher: the person at the start, the key
 * hints at the end. No ground of its own, only a hairline above it.
 * A long name is cut first, down to a few characters; only then do hints
 * drop from the end. The widths are measured (`hintsThatFit`).
 */
export function LauncherFoot({
  person,
  hints,
  waitingCount,
  version,
  onOpenAccount,
  className,
  ...rest
}: LauncherFootProps) {
  const root = useRef<HTMLDivElement>(null);
  const nameButton = useRef<HTMLButtonElement>(null);
  const nameText = useRef<HTMLSpanElement>(null);
  const waitingChip = useRef<HTMLDivElement>(null);
  const versionPlace = useRef<HTMLDivElement>(null);
  const measurer = useRef<HTMLDivElement>(null);
  const [shown, setShown] = useState(hints.length);

  // The name is cut first, down to a few characters; only then do hints drop
  // from the end. The widths are measured, so the name takes the room that a
  // dropped hint frees.
  useLayoutEffect(() => {
    const rootElement = root.current;
    const button = nameButton.current;
    const text = nameText.current;
    const row = measurer.current;
    if (!rootElement || !button || !text || !row) return;
    const measure = () => {
      const style = getComputedStyle(rootElement);
      const inner =
        rootElement.clientWidth -
        Number.parseFloat(style.paddingLeft) -
        Number.parseFloat(style.paddingRight);
      const gap = Number.parseFloat(style.columnGap) || 0;
      const hintGap = Number.parseFloat(getComputedStyle(row).columnGap) || 0;
      const widths = Array.from(row.children).map(
        (child) => child.getBoundingClientRect().width,
      );
      const chrome = button.offsetWidth - text.clientWidth;
      const nameFloor = Math.min(
        chrome + text.scrollWidth,
        chrome + nameMinimumText,
      );
      // What stands between the name and the hints, each with its gap.
      const between = [waitingChip, versionPlace].reduce(
        (sum, { current }) => sum + (current ? current.offsetWidth + gap : 0),
        0,
      );
      const room = inner - nameFloor - between - gap;
      setShown(hintsThatFit(widths, room, hintGap));
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(rootElement);
    return () => observer.disconnect();
  }, [
    hints,
    person.name,
    waitingCount,
    version?.appVersion,
    version?.serverVersion,
  ]);

  return (
    <div
      ref={root}
      className={cx(
        "relative flex min-h-control flex-none items-center gap-3 border-0 border-line border-t border-solid px-pad",
        className,
      )}
      {...rest}
    >
      <button
        ref={nameButton}
        type="button"
        onClick={onOpenAccount}
        className={cx(
          "-ml-1 inline-flex h-control-sm min-w-[0] flex-[0_1_auto] cursor-pointer select-none items-center gap-2",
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
        <span
          ref={nameText}
          className="min-w-[0] overflow-hidden text-ellipsis whitespace-nowrap"
        >
          {person.name}
        </span>
      </button>
      {waitingCount ? (
        <div ref={waitingChip} className="flex-none">
          <Chip kind="warning">
            <Icon icon={CloudSlash} small />
            <span className="[font-weight:700]! tracking-[0]! text-text tabular-nums">
              {waitingCount}
            </span>
            waiting
          </Chip>
        </div>
      ) : null}
      {version ? (
        <div ref={versionPlace} className="flex flex-none">
          <VersionLine {...version} form="line" />
        </div>
      ) : null}
      <div className="ml-auto flex h-5 flex-none items-center justify-end gap-4 overflow-hidden">
        {hints.slice(0, shown).map((hint) => (
          <Hint key={hint.label} keys={hint.keys}>
            {hint.label}
          </Hint>
        ))}
      </div>
      {/* Every hint at its full width, unseen, so the room can be measured. */}
      <div
        ref={measurer}
        aria-hidden="true"
        inert
        className="pointer-events-none invisible absolute top-0 left-0 flex h-0 gap-4 overflow-hidden whitespace-nowrap"
      >
        {hints.map((hint) => (
          <span key={hint.label} className="flex-none">
            <Hint keys={hint.keys}>{hint.label}</Hint>
          </span>
        ))}
      </div>
    </div>
  );
}
