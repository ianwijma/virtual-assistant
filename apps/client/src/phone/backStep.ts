import type { OpeningScreen } from "./openingScreen";

/** What the back button does next, nearest first. */
export type BackStep =
  | "close-sheet"
  | "close-card-list"
  | "close-area-sheet"
  | "leave-settings"
  | "to-opening-screen"
  | "leave-app";

export type BackState = {
  /** The all-areas sheet is open. */
  sheetOpen: boolean;
  /** The card list is open. */
  cardListOpen: boolean;
  /** Any other sheet is open, such as a note or a new timer. */
  areaSheetOpen: boolean;
  /** The Settings screen is shown. */
  inSettings: boolean;
  /** The key of the area that is open. */
  openKey: string;
  /** The screen the app opens on. */
  openingScreen: OpeningScreen;
  /** The set-up is shown; it handles its own back, or the system does. */
  inSetup: boolean;
};

/**
 * What back does: close the all-areas sheet, then the card list, then any other
 * sheet, then leave Settings, then go to the opening screen, then leave the app
 * (the system's own back).
 */
export function backStep(state: BackState): BackStep {
  if (state.inSetup) return "leave-app";
  if (state.sheetOpen) return "close-sheet";
  if (state.cardListOpen) return "close-card-list";
  if (state.areaSheetOpen) return "close-area-sheet";
  if (state.inSettings) return "leave-settings";
  if (state.openKey !== state.openingScreen) return "to-opening-screen";
  return "leave-app";
}
