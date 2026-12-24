import type { Bridge, DevicePersonPhoto, SpeakerChipId } from "@heem/bridge";
import { accentTextCss, lightDarkCss, onAccentCss } from "@heem/ui";
import {
  type CSSProperties,
  useCallback,
  useEffect,
  useRef,
  useState,
} from "react";
import { photoUrlOf } from "../screens/usePeople";

/** The chip beside the assistant's name while a conversation is open. */
export type SpeakerChipState =
  | {
      kind: "person";
      /** The id of the chip: a touch reports it as a wrong match. */
      chip: SpeakerChipId;
      name: string;
      /** The person's accent, as the settings carry it. */
      accent?: unknown;
      /** The photo's address (an object URL), once it is read. */
      photo?: string;
    }
  | { kind: "guest" };

const accentNames = [
  "tide",
  "ember",
  "aurora",
  "moss",
  "blossom",
  "cherry",
  "graphite",
];

/**
 * The name of a ready accent in the `accent` of `speaker.recognised`: the
 * setting is an object with `accent_name`. Undefined when the person set none
 * or an accent of their own colours (see `ownAccentStyleOf`).
 */
export function accentNameOf(accent: unknown): string | undefined {
  const name =
    accent && typeof accent === "object"
      ? (accent as { accent_name?: unknown }).accent_name
      : accent;
  return typeof name === "string" && accentNames.includes(name)
    ? name
    : undefined;
}

/**
 * The style of an own accent in the `accent` of `speaker.recognised`: its four
 * colours (the first and the second, each for light and for dark), set as the
 * built-in accents set theirs. Undefined when the accent is not "own" or lacks
 * a colour.
 */
export function ownAccentStyleOf(accent: unknown): CSSProperties | undefined {
  if (!accent || typeof accent !== "object") return undefined;
  const stored = accent as Record<string, unknown>;
  if (stored.accent_name !== "own") return undefined;
  const colour = (key: string) => {
    const value = stored[key];
    return typeof value === "string" && /^#[0-9a-fA-F]{6}$/.test(value)
      ? value
      : undefined;
  };
  const firstLight = colour("accent_own_first_light_colour");
  const firstDark = colour("accent_own_first_dark_colour");
  const secondLight = colour("accent_own_second_light_colour");
  const secondDark = colour("accent_own_second_dark_colour");
  if (!firstLight || !firstDark || !secondLight || !secondDark)
    return undefined;
  const main = lightDarkCss({ light: firstLight, dark: firstDark });
  return {
    "--accent": main,
    "--accent-2": lightDarkCss({ light: secondLight, dark: secondDark }),
    "--on-accent": onAccentCss(main),
    "--accent-text": accentTextCss(main),
    "--backdrop-a": "var(--accent)",
  } as CSSProperties;
}

/** What the chip shows when the server sends no name. Not set by the design. */
export const unnamedPersonLabel = "Someone";

export type SpeakerChipWatcher = {
  /** A touch on the person's chip: report it. The chip changes when the server sends `speaker.guest`. */
  reportWrongMatch: () => void;
  /** Drop the chip: the conversation is over without a `voice.closed`. */
  clear: () => void;
  stop: () => void;
};

/**
 * Follows the speaker's chip: `speaker.recognised` shows the person,
 * `speaker.guest` the Guest chip, `voice.closed` clears it. `onChange` gets
 * the chip each time it changes. `readPhoto` gives the address of a person's
 * photo.
 */
export function watchSpeakerChip(
  bridge: Bridge,
  onChange: (chip: SpeakerChipState | undefined) => void,
  readPhoto: (personId: string) => Promise<string | undefined>,
): SpeakerChipWatcher {
  let current: SpeakerChipState | undefined;
  const set = (next: SpeakerChipState | undefined) => {
    current = next;
    onChange(next);
  };
  const stops = [
    bridge.on("speaker.recognised", (body) => {
      const chip = body.chip;
      set({
        kind: "person",
        chip,
        name: body.name ?? unnamedPersonLabel,
        accent: body.accent,
      });
      if (!body.has_photo) return;
      readPhoto(body.person)
        .then((photo) => {
          // The chip may be another one by now.
          if (photo && current?.kind === "person" && current.chip === chip)
            set({ ...current, photo });
        })
        .catch(() => {});
    }),
    bridge.on("speaker.guest", () => set({ kind: "guest" })),
    bridge.on("voice.closed", () => set(undefined)),
  ];
  return {
    reportWrongMatch: () => {
      if (current?.kind !== "person") return;
      // The chip stays until the server sends `speaker.guest`: it discards a
      // stale report, and only an accepted one changes the conversation.
      bridge.send("speaker.wrong_match", { chip: current.chip });
    },
    clear: () => {
      if (current !== undefined) set(undefined);
    },
    stop: () => {
      for (const stop of stops) stop();
    },
  };
}

/** The speaker's chip of the open conversation, and the report of a wrong match. */
export function useSpeakerChip(bridge: Bridge): {
  chip: SpeakerChipState | undefined;
  reportWrongMatch: () => void;
  clearChip: () => void;
} {
  const [chip, setChip] = useState<SpeakerChipState | undefined>();
  const watcher = useRef<SpeakerChipWatcher | undefined>(undefined);
  useEffect(() => {
    const urls: string[] = [];
    const made = watchSpeakerChip(bridge, setChip, async (personId) => {
      const answer = await bridge.request("device_copy.person_photo_read", {
        person_id: personId,
      });
      const url = photoUrlOf(answer.body as DevicePersonPhoto);
      if (url) urls.push(url);
      return url;
    });
    watcher.current = made;
    return () => {
      made.stop();
      watcher.current = undefined;
      for (const url of urls) URL.revokeObjectURL(url);
    };
  }, [bridge]);
  const reportWrongMatch = useCallback(
    () => watcher.current?.reportWrongMatch(),
    [],
  );
  const clearChip = useCallback(() => watcher.current?.clear(), []);
  return { chip, reportWrongMatch, clearChip };
}
