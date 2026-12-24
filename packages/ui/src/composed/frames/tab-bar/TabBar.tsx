import type { Icon as PhosphorIcon } from "@heem/assets/icons";
import { SquaresFour } from "@heem/assets/icons";
import { type HTMLAttributes, useLayoutEffect, useRef } from "react";
import { useMotionTokens } from "../../../motion";
import { Count, Dot } from "../../../core/badge/Badge";
import { Icon } from "../../../core/icon/Icon";
import { cx, useChosenBox } from "../../../core/shared/hooks";
import { Glass, type GlassProps } from "../../../core/surface/Surface";
import { stretchFrames } from "./tab-line";

/** One area on the bar, or in a slot of it. */
export type TabArea = {
  key: string;
  label: string;
  icon: PhosphorIcon;
  /** A count badge. It replaces a dot on the same button. */
  count?: number;
  /** A dot: a notification arrived while another area is open. */
  dot?: boolean;
};

export type TabBarProps = Omit<
  HTMLAttributes<HTMLDivElement>,
  "children" | "onChange"
> & {
  /** The four areas the person chose, in order. */
  areas: TabArea[];
  /** The key of the area that is open. */
  openKey?: string;
  /** The word of the fixed last button. */
  allLabel?: string;
  /** The all-areas sheet is open: All is on. */
  allOpen?: boolean;
  onOpen?: (area: TabArea) => void;
  onOpenAll?: () => void;
  /** Edit mode: the four buttons are numbered slots, All stays and is on. */
  editing?: boolean;
  /** The slot to be replaced, by the number drawn in it (1 to 4). */
  chosenSlot?: number;
  onChooseSlot?: (slot: number) => void;
  /** Where glass cannot be blurred. */
  fallback?: GlassProps["fallback"];
};

const tabBase =
  "relative flex h-[calc(var(--s-12)+var(--s-1))] min-w-[0] flex-1 cursor-pointer select-none flex-col items-center justify-center gap-1 " +
  "rounded-md border border-solid px-[0px] pt-[0px] pb-[calc(var(--s-1)*2-1px)] " +
  "type-caption normal-case tracking-[-.01em]! " +
  "transition-[background-color,color,opacity] duration-fast ease-standard " +
  "hover:bg-control-hover active:bg-control-hover active:opacity-70 " +
  "outline-solid outline-transparent outline-focus outline-offset-[calc(var(--focus-ring)*-1)] focus-visible:outline-accent";

const tabOff =
  "border-transparent bg-transparent text-text-2 hover:text-text active:text-text";
const tabOn =
  "border-transparent bg-transparent text-accent-text [font-weight:600]! hover:text-accent-text active:text-accent-text";
const slotOff = "border-dashed! border-text-3 bg-transparent text-text-2";
const slotChosen =
  "border-accent bg-accent-soft text-text shadow-[inset_0_0_0_1px_var(--accent)]";

// The badge sits on the icon's top corner, out of the flow. A count sits
// further out than a dot. It turns to the other corner in right to left.
const badgeBase =
  "absolute -top-1 flex [box-shadow:0_0_0_calc(var(--s-1)/2)_var(--glass-solid)] rounded-full";
const dotSpot =
  "left-[calc(100%-var(--s-1))] rtl:left-auto rtl:right-[calc(100%-var(--s-1))]";
const countSpot =
  "left-[calc(100%-var(--s-2))] rtl:left-auto rtl:right-[calc(100%-var(--s-2))]";

function TabIcon({ area }: { area: Pick<TabArea, "icon" | "count" | "dot"> }) {
  const hasCount = area.count !== undefined;
  return (
    <span className="relative inline-flex">
      <Icon icon={area.icon} small />
      {hasCount ? (
        <span className={cx(badgeBase, countSpot)}>
          <Count value={area.count as number} />
        </span>
      ) : area.dot ? (
        <span className={cx(badgeBase, dotSpot)}>
          <Dot kind="accent" />
        </span>
      ) : null}
    </span>
  );
}

function TabWord({ children }: { children: string }) {
  return <span className="max-w-full truncate">{children}</span>;
}

// The line under the open area belongs to the bar, so it can travel. It
// stretches to the new place as "B" of the film: the head leaves first, the
// tail catches up. With reduced motion it fades in at its new place.
function useTabLine(box: { x: number; width: number } | null) {
  const line = useRef<HTMLElement>(null);
  const lastCentre = useRef<number | null>(null);
  const tokens = useMotionTokens();
  const reduced = tokens.fast === 0;
  const centre = box ? box.x + box.width / 2 : null;
  // It runs when the open place changes; the tokens are read as they are then.
  useLayoutEffect(() => {
    const element = line.current;
    const before = lastCentre.current;
    lastCentre.current = centre;
    if (!element || centre === null || before === null || before === centre) {
      return;
    }
    if (typeof element.animate !== "function") return;
    // An interrupted run starts where the line is now, not where it last settled.
    const running = element.getAnimations();
    const parent = element.offsetParent;
    let startCentre = before;
    let seenWidth: number | undefined;
    if (running.length > 0 && parent) {
      const seen = element.getBoundingClientRect();
      const frame = parent.getBoundingClientRect();
      startCentre = seen.left + seen.width / 2 - frame.left - parent.clientLeft;
      seenWidth = seen.width;
    }
    for (const animation of running) animation.cancel();
    const width = element.offsetWidth;
    if (reduced) {
      element.animate([{ opacity: 0 }, { opacity: 1 }], {
        duration: tokens.base * 1000,
        easing: "linear",
      });
      return;
    }
    const frames = stretchFrames({
      from: startCentre - (seenWidth ?? width) / 2,
      to: centre - width / 2,
      width,
      fromWidth: seenWidth,
      // One step of the spacing scale, s-1.
      pass: 4,
      fast: tokens.fast,
      base: tokens.base,
      ease: tokens.ease,
    });
    element.animate(frames, { duration: (tokens.fast + tokens.base) * 1000 });
  }, [centre]);
  return { line, centre };
}

/**
 * The floating glass bar at the foot of a narrow screen: the four areas the
 * person chose, a thin divider and the fixed All button. The one that is open
 * is on: accent icon and word, and one short accent line under it.
 */
export function TabBar({
  areas,
  openKey,
  allLabel = "All",
  allOpen,
  onOpen,
  onOpenAll,
  editing,
  chosenSlot,
  onChooseSlot,
  fallback,
  className,
  ...rest
}: TabBarProps) {
  const group = useRef<HTMLDivElement>(null);
  const box = useChosenBox(group, "[data-on]");
  const { line, centre } = useTabLine(box);
  const allIsOn = allOpen || editing;
  return (
    <div ref={group} className={cx("w-full", className)} {...rest}>
      <Glass
        thick
        fallback={fallback}
        // Without blur the bar is solid, as a sheet is: it lies over rows with words.
        // Provisional (question 58): the same ground whether it is asked for or found out.
        className={cx(
          "relative flex items-stretch p-1",
          "supports-[not(backdrop-filter:blur(1px))]:bg-glass-solid!",
          fallback === "no-blur" && "bg-glass-solid!",
        )}
      >
        {areas.map((area, index) => {
          const slot = index + 1;
          if (editing) {
            const chosen = chosenSlot === slot;
            return (
              <button
                key={area.key}
                type="button"
                aria-pressed={chosen}
                aria-label={`Slot ${slot}, ${area.label}`}
                data-tab={area.key}
                // The slots stay in reach while the all-areas sheet is open.
                data-sheet-interactive=""
                onClick={() => onChooseSlot?.(slot)}
                className={cx(tabBase, chosen ? slotChosen : slotOff)}
              >
                <span className="absolute start-[calc(var(--s-1)/2)] top-[calc(var(--s-1)/2)]">
                  <Count value={slot} neutral={!chosen} />
                </span>
                <TabIcon area={{ icon: area.icon }} />
                <TabWord>{area.label}</TabWord>
              </button>
            );
          }
          const on = !allIsOn && area.key === openKey;
          return (
            <button
              key={area.key}
              type="button"
              aria-current={on ? "page" : undefined}
              data-tab={area.key}
              data-on={on ? "" : undefined}
              onClick={() => onOpen?.(area)}
              className={cx(tabBase, on ? tabOn : tabOff)}
            >
              <TabIcon area={area} />
              <TabWord>{area.label}</TabWord>
            </button>
          );
        })}
        <span aria-hidden className="mx-1 my-2 w-px flex-none bg-line" />
        <button
          type="button"
          aria-current={allIsOn ? "page" : undefined}
          data-tab="all"
          data-on={allIsOn ? "" : undefined}
          onClick={() => onOpenAll?.()}
          className={cx(tabBase, allIsOn ? tabOn : tabOff)}
        >
          <TabIcon area={{ icon: SquaresFour }} />
          <TabWord>{allLabel}</TabWord>
        </button>
        {centre === null ? null : (
          <i
            ref={line}
            aria-hidden
            className="pointer-events-none absolute bottom-[calc(var(--s-1)*2-1px)] left-[0px] h-[calc(var(--s-1)-1px)] w-4 rounded-full bg-accent"
            style={{ transform: `translateX(calc(${centre}px - var(--s-2)))` }}
          />
        )}
      </Glass>
    </div>
  );
}
