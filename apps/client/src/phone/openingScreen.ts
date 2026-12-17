/** The screens the phone can open on. */
export const openingScreens = [
  "overview",
  "assistant",
  "timeline",
  "chat",
] as const;

export type OpeningScreen = (typeof openingScreens)[number];

/** The saved `opening_screen` value as a screen: one of the list, else the overview. */
export function resolveOpeningScreen(saved: unknown): OpeningScreen {
  return openingScreens.find((screen) => screen === saved) ?? "overview";
}
