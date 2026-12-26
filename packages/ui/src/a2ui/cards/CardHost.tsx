import {
  type ComponentType,
  createContext,
  type ReactNode,
  useContext,
} from "react";
import type { MediaPlayback } from "./playback";

/** The cards that point at a timer or a list of the household. */
export type HouseholdCardName =
  | "TimerCard"
  | "AlarmCard"
  | "ReminderCard"
  | "Checklist"
  | "Note";

export type NotificationCardName = "ApprovalPrompt" | "NotificationCard";

export type NotificationCardHostProps = {
  cardName: NotificationCardName;
  notificationId: string;
  /** The composed card takes no touch. */
  locked: boolean;
};

export type HouseholdCardProps = {
  cardName: HouseholdCardName;
  /** The id of the timer or the list it points at. */
  entryId: string;
  /** The composed card takes no touch: what this one opened closes. */
  locked: boolean;
  /** It was asked for: the content of its sheet, in its place. */
  large: boolean;
};

/**
 * What an app gives the cards an assistant composes: the data they show and
 * what they can do outside themselves. A card reaches nothing of the app but
 * this. What an app leaves out does nothing.
 */
export type CardHostParts = {
  /**
   * Opens a page in the browser. It is called only for a press, and only with
   * an `http` or `https` address.
   */
  openUrl?: (address: string) => void;
  /**
   * Draws the real timer, alarm, reminder, checklist or note a card points
   * at. Left out, such a card says that it is no longer there.
   */
  householdCard?: ComponentType<HouseholdCardProps>;
  /**
   * Draws a notification, or the approval one asks for. Left out, such a card
   * says that it is no longer there.
   */
  notificationCard?: ComponentType<NotificationCardHostProps>;
  /** The photos of the household's people by their id, for a picker. */
  usePersonPhotos?: () => Readonly<Record<string, string>>;
  /** The one playback of the app, which the media player cards share. */
  playback?: MediaPlayback;
  /** Another page, such as Settings, stands in front of the cards. */
  covered?: boolean;
  /**
   * A kept email, drawn by the app with its text and its actions. `large`: it
   * was asked for, and shows the content of its sheet in its place.
   */
  emailCard?: (emailId: string, large: boolean) => ReactNode;
};

const CardHostContext = createContext<CardHostParts>({});

/** Put around the screens that show cards. */
export function CardHost({
  parts,
  children,
}: {
  parts: CardHostParts;
  children: ReactNode;
}) {
  return (
    <CardHostContext.Provider value={parts}>
      {children}
    </CardHostContext.Provider>
  );
}

/** What the app around this card offers. */
export function useCardHost(): CardHostParts {
  return useContext(CardHostContext);
}
