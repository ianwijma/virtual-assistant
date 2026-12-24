import { CloudSlash } from "@heem/assets/icons";
import type { HTMLAttributes, MouseEventHandler, ReactNode } from "react";
import { Button } from "../../../core/button/Button";
import { Icon } from "../../../core/icon/Icon";
import { cx } from "../../../core/shared/hooks";
import { Glass } from "../../../core/surface/Surface";

/** The light of the room. The shelf fades in steps as it darkens, and is gone at the darkest. */
export type RoomLight = "day" | "dusk" | "night" | "dark";

export type GlanceBarKind = "plain" | "urgent" | "ringing";

/** The most bars the shelf holds. */
export const maxGlanceBars = 3;

const roomSteps: Record<RoomLight, string> = {
  day: "opacity-100",
  dusk: "opacity-75",
  night: "opacity-35",
  dark: "invisible opacity-0",
};

export type GlanceBarProps = Omit<
  HTMLAttributes<HTMLDivElement>,
  "title" | "children"
> & {
  /** The icon, such as `<Icon icon={Timer} />`. */
  icon: ReactNode;
  /** The title, in the heading size. */
  title: ReactNode;
  /** The line under it. */
  description?: ReactNode;
  /** The time of a running timer, shown at the end. */
  time?: ReactNode;
  /** Plain, urgent (takes the accent) or ringing (as urgent, with its Stop button). */
  kind?: GlanceBarKind;
  /** The change is kept on the tablet because home cannot be reached. */
  waiting?: boolean;
  /** The card of this bar is open as a sheet: the bar is an empty outline. */
  lifted?: boolean;
  /** A touch on the bar, which opens its card. */
  onOpen?: MouseEventHandler<HTMLButtonElement>;
  /** Stops the ringing timer. The Stop button shows only on a ringing bar. */
  onStop?: MouseEventHandler<HTMLButtonElement>;
};

const accentGround =
  "[background:linear-gradient(var(--accent-soft),var(--accent-soft)),var(--control)] " +
  "hover:[background:linear-gradient(var(--accent-soft),var(--accent-soft)),var(--control-hover)] " +
  "border-[color:color-mix(in_srgb,var(--accent)_45%,transparent)]";

/**
 * One glance bar: the closed card, compact and flat, on the shelf's glass.
 * An icon, a title in the heading size and one line under it.
 */
export function GlanceBar({
  icon,
  title,
  description,
  time,
  kind = "plain",
  waiting,
  lifted,
  onOpen,
  onStop,
  className,
  ...rest
}: GlanceBarProps) {
  const accented = kind !== "plain";
  return (
    <div
      className={cx(
        "relative flex min-h-row min-w-[0] flex-[0_1_calc(var(--s-16)*4)] items-center gap-2 rounded-md border border-solid px-3 py-2 text-left text-text",
        "[transition:background_var(--t-fast)_var(--ease),scale_var(--t-fast)_var(--spring)]",
        "cursor-pointer active:scale-[.98] motion-reduce:active:scale-100 in-[.reduced-motion]:active:scale-100",
        accented
          ? accentGround
          : "border-line bg-control hover:bg-control-hover active:bg-control-hover",
        // Its card is open as a sheet: only the outline is left, the content is drawn there.
        lifted &&
          "[background:transparent]! border-line! shadow-none [&>*]:invisible",
        className,
      )}
      {...rest}
    >
      <button
        type="button"
        onClick={onOpen}
        className={cx(
          "flex min-w-[0] flex-1 cursor-pointer items-center gap-2 text-left text-text outline-none",
          // The stretched cover carries the pointer and the focus ring of the whole bar.
          "after:absolute after:inset-[0px] after:rounded-md after:outline-solid after:outline-transparent after:outline-focus after:outline-offset-[calc(var(--focus-ring)*-1)] focus-visible:after:outline-accent",
        )}
      >
        <span
          className={cx(
            "flex flex-none items-center",
            accented ? "text-accent-text" : "text-text-2",
          )}
        >
          {icon}
        </span>
        <span className="flex min-w-[0] flex-1 flex-col">
          <span className="type-heading overflow-hidden text-ellipsis whitespace-nowrap">
            {title}
          </span>
          {waiting ? (
            <span className="type-label flex items-center gap-1 whitespace-nowrap text-text-2">
              <Icon icon={CloudSlash} small />
              Waiting to send
            </span>
          ) : description ? (
            <span className="type-label overflow-hidden text-ellipsis whitespace-nowrap text-text-2">
              {description}
            </span>
          ) : null}
        </span>
      </button>
      {time || kind === "ringing" ? (
        <span className="pointer-events-none relative flex flex-none items-center gap-2">
          {time ? (
            <span className="type-heading whitespace-nowrap text-text tabular-nums">
              {time}
            </span>
          ) : null}
          {kind === "ringing" ? (
            <Button
              kind="primary"
              size="small"
              onClick={onStop}
              // A full touch target where the screen is narrow or low.
              className="pointer-events-auto max-[600px]:h-control [@media(max-height:500px)]:h-control"
            >
              Stop
            </Button>
          ) : null}
        </span>
      ) : null}
    </div>
  );
}

export type ShelfAssistant = {
  /** The assistant's name, for the dot's screen reader name. */
  name: string;
};

export type IdleShelfProps = Omit<
  HTMLAttributes<HTMLDivElement>,
  "children"
> & {
  /** The glance bars, the most pressing first. Only the first three show. */
  bars?: GlanceBarProps[];
  /** One for each assistant. With one or none there are no dots. */
  assistants?: ShelfAssistant[];
  /** The index of the assistant whose figure is shown. */
  activeAssistant?: number;
  /** A touch on a dot changes the figure. */
  onSelectAssistant?: (index: number) => void;
  /** The left end, kept for the figure that stands above it. Off: the shelf holds only bars. */
  stand?: boolean;
  /** The light of the room: the shelf fades with it. */
  room?: RoomLight;
  /** Where glass cannot be drawn. */
  fallback?: "no-blur" | "solid";
};

/**
 * The slim glass shelf along the foot of the household tablet's idle screen:
 * the dots that switch between the figures at its left, up to three glance
 * bars at its right. The client sets its place (floating, inset from the edges).
 */
export function IdleShelf({
  bars = [],
  assistants = [],
  activeAssistant = 0,
  onSelectAssistant,
  stand = true,
  room = "day",
  fallback,
  className,
  ...rest
}: IdleShelfProps) {
  return (
    <Glass
      fallback={fallback}
      className={cx(
        "flex min-h-[calc(var(--row-h)+var(--s-3)*2)] items-center gap-3 rounded-xl! p-3",
        // Narrow: the dots on a row of their own, the bars under each other.
        "max-[600px]:flex-col max-[600px]:items-stretch max-[600px]:gap-2",
        // Visibility is part of the transition: it flips to hidden only at its end.
        "transition-[opacity,visibility] duration-slow ease-standard",
        roomSteps[room],
        className,
      )}
      // Gone for touch, focus and screen readers at once; the fade is only to see.
      inert={room === "dark"}
      {...rest}
    >
      {stand ? (
        // Narrow or low: only as wide as the dots, and gone without any.
        <div className="flex w-[calc(var(--s-16)*3)] flex-none items-center justify-center self-stretch max-[600px]:w-auto max-[600px]:empty:hidden [@media(max-height:500px)]:w-auto [@media(max-height:500px)]:empty:hidden">
          {assistants.length > 1 ? (
            <div className="flex items-center">
              {assistants.map((assistant, index) => (
                <button
                  // The assistants have no id of their own: the place is the key.
                  key={`${assistant.name}-${index}`}
                  type="button"
                  aria-label={assistant.name}
                  aria-current={index === activeAssistant || undefined}
                  onClick={() => onSelectAssistant?.(index)}
                  className="group grid h-control w-control-sm cursor-pointer place-items-center rounded-full outline-solid outline-transparent outline-focus focus-visible:outline-accent max-[600px]:w-control [@media(max-height:500px)]:w-control"
                >
                  <span
                    className={cx(
                      "size-2 rounded-full transition-[background-color,scale] duration-fast ease-[var(--ease),var(--spring)] group-active:scale-150",
                      index === activeAssistant
                        ? "bg-accent"
                        : "bg-text-3 group-hover:bg-text-2",
                    )}
                  />
                </button>
              ))}
            </div>
          ) : null}
        </div>
      ) : null}
      <div className="flex min-w-[0] flex-1 justify-end gap-2 max-[600px]:flex-none max-[600px]:flex-col max-[600px]:empty:hidden max-[600px]:[&>*]:flex-none">
        {bars.slice(0, maxGlanceBars).map((bar, index) => (
          <GlanceBar key={`${index}-${String(bar.title)}`} {...bar} />
        ))}
      </div>
    </Glass>
  );
}
