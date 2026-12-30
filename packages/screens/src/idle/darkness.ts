import type { RoomLight } from "@heem/ui";

/** How dark the idle screen is. The same four steps as the light of the room on the shelf. */
export type IdleDarkness = RoomLight;

/** The screen shown at night: the clock alone, or the figure asleep (never fully black). */
export type NightScreen = "clock" | "figure_asleep";

/** What the figure does on the idle screen. `hidden`: it cannot be seen, so it is not drawn. */
export type IdleFigureRest = "awake" | "asleep" | "hidden";

/**
 * How much shows at each step of the dark of what has to stay readable: the
 * clock, and a bar across the top.
 */
export const readableOpacity: Record<IdleDarkness, number> = {
  day: 1,
  dusk: 0.9,
  night: 0.7,
  dark: 0.45,
};

/** With `figure_asleep` it stops at night: the screen is never fully black. */
export function shownDarkness(
  darkness: IdleDarkness,
  nightScreen: NightScreen,
): IdleDarkness {
  return nightScreen === "figure_asleep" && darkness === "dark"
    ? "night"
    : darkness;
}

/** From the night on the text is light on black. */
export const isDarkStep = (shown: IdleDarkness) =>
  shown === "night" || shown === "dark";

/**
 * The figure sleeps at the night step, when it is night (see `isNight`) and no
 * timer or alarm rings. At "dark" only the clock is left.
 */
export function figureRestAt(
  darkness: IdleDarkness,
  night: boolean,
  ringing: boolean,
): IdleFigureRest {
  if (darkness === "dark") return "hidden";
  return darkness === "night" && night && !ringing ? "asleep" : "awake";
}

/** The setting `light_and_dark`: what drives the look, and so the darkening. */
export type LightAndDark =
  | "follow_device"
  | "light"
  | "dark"
  | "time_of_day"
  | "room_light";

/** The hours used when a tablet has none stored. */
export const defaultNightStartsAt = "21:00";
export const defaultNightEndsAt = "07:00";

function minutesOfDay(clockTime: string): number | undefined {
  const match = /^(\d{1,2}):(\d{2})$/.exec(clockTime);
  if (!match) return undefined;
  const hours = Number(match[1]);
  const minutes = Number(match[2]);
  if (hours > 23 || minutes > 59) return undefined;
  return hours * 60 + minutes;
}

/**
 * How dark the screen is by the hours. Inside the night hours it is "dark"
 * (the clock alone), or "night" when the figure stays asleep. An end that is
 * not after the start runs past midnight. An unreadable time uses the default hours.
 */
export function darknessByHours(
  now: Date,
  startsAt: string | undefined,
  endsAt: string | undefined,
  nightScreen: NightScreen,
): IdleDarkness {
  const starts =
    minutesOfDay(startsAt ?? defaultNightStartsAt) ??
    (minutesOfDay(defaultNightStartsAt) as number);
  const ends =
    minutesOfDay(endsAt ?? defaultNightEndsAt) ??
    (minutesOfDay(defaultNightEndsAt) as number);
  const current = now.getHours() * 60 + now.getMinutes();
  const inside =
    ends > starts
      ? current >= starts && current < ends
      : current >= starts || current < ends;
  if (!inside) return "day";
  return nightScreen === "figure_asleep" ? "night" : "dark";
}

/**
 * How dark the screen is for the setting `light_and_dark`. `room_light` uses
 * `roomLightStep` (the step the caller worked out from the light sensor); the
 * hours stay the fallback while there is none. A missing setting does the
 * same: a new tablet follows the light in the room. With `figure_asleep` it never
 * goes past night.
 */
export function darknessFor(
  lightAndDark: LightAndDark | undefined,
  now: Date,
  startsAt: string | undefined,
  endsAt: string | undefined,
  nightScreen: NightScreen,
  roomLightStep?: IdleDarkness,
): IdleDarkness {
  switch (lightAndDark) {
    case undefined: // A new tablet follows the light in the room.
    case "room_light":
      if (roomLightStep === undefined) {
        return darknessByHours(now, startsAt, endsAt, nightScreen);
      }
      return roomLightStep === "dark" && nightScreen === "figure_asleep"
        ? "night"
        : roomLightStep;
    case "dark":
      return nightScreen === "figure_asleep" ? "night" : "dark";
    case "light":
    case "follow_device":
      return "day";
    default:
      // time_of_day.
      return darknessByHours(now, startsAt, endsAt, nightScreen);
  }
}

/**
 * Whether it is night for the figure, which may then sleep. A tablet that is
 * set to always be dark says nothing about that: the light in the room does,
 * or the hours while there is none. Otherwise the step of the screen does.
 */
export function isNight(
  lightAndDark: LightAndDark | undefined,
  now: Date,
  startsAt: string | undefined,
  endsAt: string | undefined,
  roomLightStep?: IdleDarkness,
): boolean {
  const step = darknessFor(
    lightAndDark === "dark" ? "room_light" : lightAndDark,
    now,
    startsAt,
    endsAt,
    "figure_asleep",
    roomLightStep,
  );
  return step === "night";
}
