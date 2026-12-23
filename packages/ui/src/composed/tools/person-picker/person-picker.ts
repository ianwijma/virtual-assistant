import type { ReactNode } from "react";

/** One person, a guest or a device to choose. */
export type PickerChoice = {
  /** What the answer names: a person's or a device's id. */
  id: string;
  name: string;
  /** The letter in the ring, when there is no photo. */
  initial?: string;
  /** The person's accent class, such as `accent-tide`. A guest has none. */
  accentClass?: string;
  /** A photo: its address, or `true` for the stand-in. */
  photo?: string | boolean;
  /** A guest: a neutral ring and the user icon. */
  guest?: boolean;
  /** The person who is signed in: a green dot and "Signed in" under the name. */
  signedIn?: boolean;
  /** A line under the name, such as a room when two names are the same. */
  note?: string;
  /** A device that cannot be reached: dimmed, "Offline", and cannot be chosen. */
  offline?: boolean;
  /** A device's icon. With it the choice is a box with this icon, not an avatar. */
  deviceIcon?: ReactNode;
};

/**
 * The choice after a touch. One at a time, a touch on the chosen one keeps
 * it chosen; with several, a touch turns one on or off.
 */
export function chooseIn(
  chosen: readonly string[],
  choiceId: string,
  several: boolean,
): string[] {
  if (!several) return [choiceId];
  return chosen.includes(choiceId)
    ? chosen.filter((id) => id !== choiceId)
    : [...chosen, choiceId];
}

/** The line under the title of a card that asks for a person or a device. */
export function questionOf(
  kind: "person" | "device",
  several: boolean,
): string {
  if (several) return "Choose one or more.";
  return kind === "device" ? "Choose one device." : "Choose one person.";
}
