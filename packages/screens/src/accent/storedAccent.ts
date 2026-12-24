// An accent as it is stored (the `accent` setting), and what the pages make of it.

import {
  type AccentChoice,
  type AccentColours,
  contrastOf,
  hueOfHex,
  isSamePair,
  type LightAndDarkColour,
  lightDarkCss,
  mainColourPair,
  onAccentColour,
  readyPairs,
  secondColourPair,
} from "@heem/ui";

/** The two colours of an accent of one's own, each for light and for dark. */
export type OwnColours = {
  first: LightAndDarkColour;
  second: LightAndDarkColour;
};

/** An accent as stored: a built-in name, or "own" with its two colours. */
export type StoredAccent = {
  name: string;
  colours?: OwnColours;
};

/** The accent inside a stored `accent` value: its name and, for "own", its colours. */
export function accentFromWire(value: unknown): StoredAccent | undefined {
  const stored = (value ?? {}) as {
    accent_name?: unknown;
    accent_own_first_light_colour?: unknown;
    accent_own_first_dark_colour?: unknown;
    accent_own_second_light_colour?: unknown;
    accent_own_second_dark_colour?: unknown;
  };
  if (typeof stored.accent_name !== "string") return undefined;
  const firstLight = stored.accent_own_first_light_colour;
  const firstDark = stored.accent_own_first_dark_colour;
  const secondLight = stored.accent_own_second_light_colour;
  const secondDark = stored.accent_own_second_dark_colour;
  return typeof firstLight === "string" &&
    typeof firstDark === "string" &&
    typeof secondLight === "string" &&
    typeof secondDark === "string"
    ? {
        name: stored.accent_name,
        colours: {
          first: {
            light: firstLight.toLowerCase(),
            dark: firstDark.toLowerCase(),
          },
          second: {
            light: secondLight.toLowerCase(),
            dark: secondDark.toLowerCase(),
          },
        },
      }
    : { name: stored.accent_name };
}

/** The `accent` value to store; `null` clears the setting at its scope. */
export function accentToWire(accent: StoredAccent | undefined) {
  if (!accent) return null;
  const { name, colours } = accent;
  return {
    accent_name: name,
    ...(colours
      ? {
          accent_own_first_light_colour: colours.first.light,
          accent_own_first_dark_colour: colours.first.dark,
          accent_own_second_light_colour: colours.second.light,
          accent_own_second_dark_colour: colours.second.dark,
        }
      : {}),
  };
}

/** The same accent, by value. */
export function isSameAccent(
  a: StoredAccent | undefined,
  b: StoredAccent | undefined,
): boolean {
  return JSON.stringify(accentToWire(a)) === JSON.stringify(accentToWire(b));
}

/** The plain page behind everything, in light and in dark (tokens.md "bg"). */
const pageColours = { light: "#F4F5F7", dark: "#0B0D10" };

/**
 * Text stays readable on the accent, and the accent stays readable as text on
 * the page (docs/design/visual/tokens.md "Accents"). The built-in ones are made
 * so. On an own one, the first colour has to reach 4.5 to 1 both as text on
 * itself, whichever of white or near-black reads better, and as text on the
 * page of its own mode, in light and in dark.
 */
export function isReadableAccent(accent: StoredAccent): boolean {
  if (accent.name !== "own" || !accent.colours) return true;
  const { light, dark } = accent.colours.first;
  const textOnAccent = [light, dark].every(
    (colour) => contrastOf(colour, onAccentColour(colour)) >= 4.5,
  );
  const textOnPage =
    contrastOf(light, pageColours.light) >= 4.5 &&
    contrastOf(dark, pageColours.dark) >= 4.5;
  return textOnAccent && textOnPage;
}

/** The hues of a colour made by the wheel; the wheel's start when there is none. */
export function huesOf(colours: OwnColours | undefined): [number, number] {
  return colours
    ? [hueOfHex(colours.first.light), hueOfHex(colours.second.light)]
    : [5, 75];
}

/** The colours after a wheel move: a handle whose hue did not change keeps its stored colour. */
export function ownColoursAfter(
  current: OwnColours | undefined,
  hues: [number, number],
  next: [number, number],
): OwnColours {
  return {
    first:
      current && next[0] === hues[0] ? current.first : mainColourPair(next[0]),
    second:
      current && next[1] === hues[1]
        ? current.second
        : secondColourPair(next[1]),
  };
}

/** The two colours as CSS, to draw. */
export function cssOf(colours: OwnColours): AccentColours {
  return [lightDarkCss(colours.first), lightDarkCss(colours.second)];
}

/** A stored accent that is a ready pair: the same colour for light and dark. */
export function readyPairOf(colours: OwnColours): AccentColours | undefined {
  const { first, second } = colours;
  if (first.light !== first.dark || second.light !== second.dark)
    return undefined;
  return readyPairs.find((pair) =>
    isSamePair(pair, [first.light, second.light]),
  );
}

/** A stored accent as the picker's choice. */
export function choiceOf(stored: StoredAccent): AccentChoice {
  if (stored.name !== "own" || !stored.colours)
    return { kind: "accent", accent: stored.name };
  const pair = readyPairOf(stored.colours);
  return pair
    ? { kind: "pair", colors: pair }
    : { kind: "own", colors: cssOf(stored.colours) };
}

/** The picker's choice as it is stored; `ownColours` are those of "Your own". */
export function storedOf(
  choice: AccentChoice,
  ownColours: OwnColours | undefined,
): StoredAccent {
  if (choice.kind === "accent") return { name: choice.accent };
  if (choice.kind === "own") return { name: "own", colours: ownColours };
  const [first, second] = choice.colors.map((colour) => colour.toLowerCase());
  return {
    name: "own",
    colours: {
      first: { light: first, dark: first },
      second: { light: second, dark: second },
    },
  };
}
