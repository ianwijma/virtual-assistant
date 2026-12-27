import { type GlanceBarProps, IdleShelf, type ShelfAssistant } from "@heem/ui";
import { type ReactNode, useEffect, useState } from "react";
import {
  figureRestAt,
  type IdleDarkness,
  type IdleFigureRest,
  type NightScreen,
} from "./darkness";

/** How often the clock moves a little, to protect the screen. Not set by the design. */
export const clockShiftIntervalMs = 5 * 60 * 1000;

/** The places the clock moves between, in px from its home. Not set by the design. */
export const clockShiftOffsets: ReadonlyArray<{ x: number; y: number }> = [
  { x: 0, y: 0 },
  { x: 6, y: 4 },
  { x: 12, y: 0 },
  { x: 6, y: -4 },
];

/** How much of the photo shows at each step of the dark. */
const photoOpacity: Record<IdleDarkness, number> = {
  day: 1,
  dusk: 0.7,
  night: 0.3,
  dark: 0,
};

/** The clock is always shown; at the darkest it is dim. */
const clockOpacity: Record<IdleDarkness, number> = {
  day: 1,
  dusk: 0.9,
  night: 0.7,
  dark: 0.45,
};

const figureOpacity: Record<IdleDarkness, number> = {
  day: 1,
  dusk: 1,
  night: 0.5,
  dark: 0,
};

export type IdleScreenProps = {
  /** The wallpaper, such as a family photo. Without one, a plain ground. */
  wallpaperUrl?: string;
  /** The time the clock shows. The client updates it. */
  now: Date;
  /** The glance bars, the most pressing first. */
  bars: GlanceBarProps[];
  /** The whole figure of the assistant that is shown, resting as the darkness asks. */
  figure: (rest: IdleFigureRest) => ReactNode;
  /** One for each assistant: the shelf shows dots when there are several. */
  assistants?: ShelfAssistant[];
  activeAssistant?: number;
  onSelectAssistant?: (index: number) => void;
  /** How dark it is now. With `figure_asleep` the client never passes "dark". */
  darkness: IdleDarkness;
  /** Whether it is night, so that the figure may sleep. A dark screen by day is not. */
  night: boolean;
  /** Which night screen is set: the clock alone, or the figure asleep. */
  nightScreen: NightScreen;
  /** A touch anywhere on the idle screen. */
  onTouch: () => void;
  /** What does not work on this device now, such as its microphone. */
  fault?: string;
};

const timeFormat = new Intl.DateTimeFormat(undefined, {
  hour: "2-digit",
  minute: "2-digit",
});
const dateFormat = new Intl.DateTimeFormat(undefined, {
  weekday: "long",
  day: "numeric",
  month: "long",
});

/**
 * The household tablet's idle screen: the wallpaper, a large clock at the
 * top left, the figure standing on the glass shelf at the bottom and the
 * glance bars in the shelf. One screen whose parts fade as the room darkens.
 * No hint of how to call the assistant is written on it.
 */
export function IdleScreen({
  wallpaperUrl,
  now,
  bars,
  figure,
  assistants = [],
  activeAssistant = 0,
  onSelectAssistant,
  darkness,
  night,
  nightScreen,
  onTouch,
  fault,
}: IdleScreenProps) {
  const [shiftIndex, setShiftIndex] = useState(0);
  useEffect(() => {
    const timer = setInterval(
      () => setShiftIndex((index) => (index + 1) % clockShiftOffsets.length),
      clockShiftIntervalMs,
    );
    return () => clearInterval(timer);
  }, []);
  const shift = clockShiftOffsets[shiftIndex] ?? clockShiftOffsets[0];
  // `figure_asleep` stops at night: the screen is never fully black.
  const shown: IdleDarkness =
    nightScreen === "figure_asleep" && darkness === "dark" ? "night" : darkness;
  const ringing = bars.some((bar) => bar.kind === "ringing");

  return (
    <div
      data-darkness={shown}
      // Black behind the photo, and the dark scheme for the text at night.
      className={`absolute inset-[0px] overflow-hidden text-text ${
        shown === "night" || shown === "dark" ? "dark" : ""
      }`}
      style={{ backgroundColor: "#000" }}
    >
      {/* A touch anywhere shows the areas. It is the lowest layer: the other
          layers let touches through, except the buttons of the shelf (dots, bars, Stop). */}
      <button
        type="button"
        aria-label="Show the areas"
        onClick={onTouch}
        className="absolute inset-[0px] cursor-pointer border-0 bg-transparent p-0"
      />
      <div
        aria-hidden
        className="pointer-events-none absolute inset-[0px] bg-cover bg-center transition-opacity duration-slow ease-standard"
        style={{
          backgroundImage: wallpaperUrl ? `url("${wallpaperUrl}")` : undefined,
          backgroundColor: wallpaperUrl ? undefined : "var(--bg)",
          opacity: photoOpacity[shown],
        }}
      />
      {/* Narrow: the clock, the figure and the shelf are one column. The figure
          stands on the shelf and takes the room left under the clock, so it
          never covers it. Wider: no box of its own. Everything keeps clear of
          the system bars and cutouts. */}
      <div className="pointer-events-none contents max-[600px]:absolute max-[600px]:top-[calc(var(--s-8)+var(--safe-top,0px))] max-[600px]:right-[calc(var(--s-6)+var(--safe-right,0px))] max-[600px]:bottom-[calc(var(--s-6)+var(--safe-bottom,0px))] max-[600px]:left-[calc(var(--s-6)+var(--safe-left,0px))] max-[600px]:flex max-[600px]:flex-col max-[600px]:items-center max-[600px]:gap-3">
        <div
          className="pointer-events-none absolute top-[calc(var(--s-8)+var(--safe-top,0px))] left-[calc(var(--s-12)+var(--safe-left,0px))] flex flex-col transition-[opacity,transform] duration-slow ease-standard max-[600px]:static max-[600px]:flex-none max-[600px]:self-start max-[600px]:pl-[var(--s-6)]"
          style={{
            opacity: clockOpacity[shown],
            transform: `translate(${shift.x}px, ${shift.y}px)`,
          }}
        >
          <time
            dateTime={now.toISOString()}
            // A 12-hour time is longer: smaller on a phone, to stay on a line.
            className={`type-display-xl whitespace-nowrap ${
              timeFormat.format(now).length > 5
                ? "max-[600px]:text-[length:17vw]!"
                : ""
            }`}
          >
            {timeFormat.format(now)}
          </time>
          <span className="type-title text-text-2">
            {dateFormat.format(now)}
          </span>
        </div>
        {fault ? (
          <span
            role="status"
            // At the top right, and under the clock on a narrow screen. It
            // moves and dims with the clock.
            className="pointer-events-none absolute top-[calc(var(--s-8)+var(--safe-top,0px))] right-[calc(var(--s-6)+var(--safe-right,0px))] rounded-lg bg-glass-solid px-4 py-2 type-label text-danger transition-[opacity,transform] duration-slow ease-standard max-[600px]:static max-[600px]:flex-none max-[600px]:self-start"
            style={{
              opacity: clockOpacity[shown],
              transform: `translate(${-shift.x}px, ${shift.y}px)`,
            }}
          >
            {fault}
          </span>
        ) : null}
        <div
          // Low: at the right, clear of the clock.
          className="pointer-events-none absolute bottom-[calc(var(--s-3)+var(--s-16)*2+var(--safe-bottom,0px))] left-[calc(var(--s-6)+var(--safe-left,0px))] flex transition-opacity duration-slow ease-standard max-[600px]:static max-[600px]:min-h-[0] max-[600px]:w-full max-[600px]:flex-1 max-[600px]:items-end max-[600px]:justify-center max-[600px]:[container-type:size] max-[600px]:[&>*]:h-[min(40dvh,320px,100cqh,100cqw)]! [@media(max-height:500px)]:right-[calc(var(--s-6)+var(--safe-right,0px))] [@media(max-height:500px)]:left-auto"
          style={{ opacity: figureOpacity[shown] }}
        >
          {figure(figureRestAt(shown, night, ringing))}
        </div>
        <IdleShelf
          // A bar with no action of its own passes the touch on: the areas open.
          bars={bars.map((bar) => ({
            ...bar,
            onOpen: bar.onOpen ?? onTouch,
          }))}
          assistants={assistants}
          activeAssistant={activeAssistant}
          onSelectAssistant={onSelectAssistant}
          room={shown}
          // Inert shelf space lets a touch through to the idle action; the dots,
          // the bars and Stop are buttons and stay interactive.
          className="pointer-events-none absolute right-[calc(var(--s-6)+var(--safe-right,0px))] bottom-[calc(var(--s-6)+var(--safe-bottom,0px))] left-[calc(var(--s-6)+var(--safe-left,0px))] max-[600px]:static max-[600px]:flex-none max-[600px]:self-stretch [&_button]:pointer-events-auto"
        />
      </div>
    </div>
  );
}
