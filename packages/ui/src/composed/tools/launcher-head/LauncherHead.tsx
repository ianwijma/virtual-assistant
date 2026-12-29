import { CaretLeft, SquaresFour } from "@heem/assets/icons";
import {
  type HTMLAttributes,
  type KeyboardEvent,
  type ReactNode,
  useRef,
  useState,
} from "react";
import { Banner } from "../../../core/banner/Banner";
import { Button } from "../../../core/button/Button";
import { ChipRow, ChoiceChip } from "../../../core/chip/Chip";
import { WaitLine } from "../../../core/progress/Progress";
import { Search } from "../../../core/search/Search";
import { cx, useControlled } from "../../../core/shared/hooks";
import { escapeStep, type HeadFocus, nextFocus } from "./launcher-head";

/** One of the person's areas: a chip that opens it. */
export type LauncherArea = {
  id: string;
  name: string;
  icon: ReactNode;
  /** What the line says while this area is open, such as "Search the clipboard". */
  placeholder: string;
};

/** A pointer or keyboard state drawn as a still, with the pseudo-states addon. */
export type LauncherChipState = "hover" | "active" | "focus";

export type LauncherHeadProps = {
  /** The person's areas, in order. The All chip is added after them. */
  areas: LauncherArea[];
  /** The line says this while no area is open. */
  placeholder: string;
  /** The words in the line. */
  value?: string;
  defaultValue?: string;
  onValueChange?: (value: string) => void;
  /** The open area's id, or `null` for none. */
  area?: string | null;
  onAreaChange?: (area: string | null) => void;
  /** All was chosen. What it opens is not decided yet. */
  onAllChosen?: () => void;
  /** Esc with no words and no area: close the launcher. */
  onClose?: () => void;
  /** A view is open: a Back button stands before the line. */
  onBack?: () => void;
  /** What is under the head takes the keyboard: Tab goes on into it. */
  tabGoesOn?: boolean;
  /** Talking: the compact chat bar takes the line's place and the chips go. It is the conversation's own part. */
  chatBar?: ReactNode;
  /** The server is waited for: the thin line shows over the hairline. */
  waiting?: boolean;
  /** The wait line stands still, for a still picture. */
  waitStill?: boolean;
  /** Home cannot be reached: the banner under the head, with the time of the copy. */
  unreachable?: { copyFrom: string; onTryAgain?: () => void };
  /** For stills: the caret rests, as when the keyboard is on a chip. */
  away?: boolean;
  /** For stills: a chip, by area id (or "all"), held in a pointer or keyboard state. */
  chipStates?: Record<string, LauncherChipState>;
  className?: string;
} & Pick<HTMLAttributes<HTMLDivElement>, "aria-label">;

const hairline = "border-b border-line border-solid";

/**
 * The top of the desktop launcher: the search line and, under it, the chips
 * of the areas and All. It has no ground: the window's thick glass is the
 * ground. The keyboard stays in the line while Up and Down move the list's
 * highlight (the list's part); Tab, Left, Right and Esc are here.
 */
export function LauncherHead({
  areas,
  placeholder,
  value,
  defaultValue,
  onValueChange,
  area,
  onAreaChange,
  onAllChosen,
  onClose,
  onBack,
  tabGoesOn,
  chatBar,
  waiting,
  waitStill,
  unreachable,
  away,
  chipStates,
  className,
  "aria-label": ariaLabel = "Search",
}: LauncherHeadProps) {
  const root = useRef<HTMLDivElement>(null);
  const [words, setWords] = useControlled(
    value,
    defaultValue ?? "",
    onValueChange,
  );
  const [openArea, setOpenArea] = useControlled<string | null>(
    area,
    null,
    onAreaChange,
  );
  const [onChip, setOnChip] = useState(false);
  const open = areas.find((one) => one.id === openArea);
  const chipCount = areas.length + 1;
  const resting = away ?? onChip;

  const focusLine = () => root.current?.querySelector("input")?.focus();
  const focusChip = (place: number) =>
    root.current
      ?.querySelector<HTMLElement>(`[data-chip-place="${place}"]`)
      ?.focus();

  const where = (target: EventTarget): HeadFocus => {
    const chip = (target as HTMLElement).closest<HTMLElement>(
      "[data-chip-place]",
    );
    return chip ? Number(chip.dataset.chipPlace) : "line";
  };

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key === "Escape" && !event.defaultPrevented) {
      const step = escapeStep(words, open !== undefined);
      if (step === "clear-words") setWords("");
      else if (step === "leave-area") setOpenArea(null);
      else onClose?.();
      event.preventDefault();
      event.stopPropagation();
      return;
    }
    const next = nextFocus(
      where(event.target),
      event.key,
      event.shiftKey,
      // The talking view has no chips: Tab is left to the chat bar.
      chatBar ? 0 : chipCount,
      tabGoesOn,
    );
    if (next === undefined) return;
    event.preventDefault();
    if (next === "line") focusLine();
    else focusChip(next);
  };

  const choose = (id: string | null) => {
    if (id === null) onAllChosen?.();
    else setOpenArea(id);
    // The keyboard goes back to the line.
    focusLine();
  };

  return (
    <>
      <search
        ref={root}
        data-launcher-head=""
        aria-label={ariaLabel}
        className={cx(
          "relative flex flex-none flex-col",
          hairline,
          chatBar ? "px-3 py-2" : undefined,
          className,
        )}
        onKeyDown={onKeyDown}
        onFocus={(event) => setOnChip(where(event.target) !== "line")}
      >
        {chatBar ?? (
          <>
            <div className="flex items-center">
              {onBack ? (
                <Button
                  kind="quiet"
                  size="small"
                  iconOnly
                  aria-label="Back"
                  icon={<CaretLeft />}
                  onClick={() => {
                    onBack();
                    focusLine();
                  }}
                  className="ml-3 flex-none"
                />
              ) : null}
              <Search
                launcher
                value={words}
                onValueChange={setWords}
                placeholder={open ? open.placeholder : placeholder}
                className={cx(
                  "min-w-[0] flex-1",
                  onBack ? "pl-2!" : undefined,
                  resting ? "caret-transparent!" : undefined,
                )}
              />
            </div>
            <ChipRow aria-label="Areas" className="px-2! pt-1! pb-2!">
              {areas.map((one, place) => (
                <ChoiceChip
                  key={one.id}
                  icon={one.icon}
                  chosen={one.id === openArea}
                  data-chip-place={place}
                  data-state={chipStates?.[one.id]}
                  onClick={() => choose(one.id)}
                  className="flex-auto! gap-[calc(var(--s-1)/2)]! px-1!"
                >
                  {one.name}
                </ChoiceChip>
              ))}
              <ChoiceChip
                icon={<SquaresFour />}
                data-chip-place={areas.length}
                data-state={chipStates?.all}
                onClick={() => choose(null)}
                className="flex-none! gap-[calc(var(--s-1)/2)]! px-2!"
              >
                All
              </ChoiceChip>
            </ChipRow>
          </>
        )}
        {waiting && !unreachable ? (
          <WaitLine
            still={waitStill}
            className="absolute! inset-x-0 -bottom-px w-auto"
          />
        ) : null}
      </search>
      {unreachable ? (
        <Banner
          kind="warning"
          className="flex-none"
          action={
            <Button size="small" onClick={unreachable.onTryAgain}>
              Try again
            </Button>
          }
        >
          Home cannot be reached. Copy from {unreachable.copyFrom}.
        </Banner>
      ) : null}
    </>
  );
}
