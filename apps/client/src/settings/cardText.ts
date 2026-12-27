// What notification cards show while the screen is shared: the commands of
// apps/client/src-tauri/src/card_text behind a small interface, and an
// in-memory fake for a plain browser. The choices are kept on this computer and
// hold at once, not through the draft: a person changes them just before a call.
import type { CardDetail } from "../notifications/cardDetail";
import { onDesktopEvent } from "./desktopEvent";

/** Mirrors `CardTextStatus` of the desktop. */
export type CardTextStatus = {
  detailWhileShared: CardDetail;
  /** The switch: the cards act as if the screen is shared. */
  treatedAsShared: boolean;
  /** How well this computer notices by itself that its screen is shared. */
  noticing: "always" | "mostly" | "rarely" | "never";
};

export interface CardTextApi {
  read(): Promise<CardTextStatus>;
  chooseDetail(detail: CardDetail): Promise<void>;
  treatAsShared(on: boolean): Promise<void>;
  /** The tray menu has the switch too. */
  onStatus(
    callback: (status: CardTextStatus) => void,
    onSubscribed?: () => void,
  ): () => void;
  /**
   * Whether the cards show at the top right only after the person signed out of
   * the computer and in again (GNOME on Wayland).
   */
  needsNewSignIn(): Promise<boolean>;
}

/** The commands of the desktop app. */
export function tauriCardTextApi(): CardTextApi {
  const invoke = async <Answer>(
    name: string,
    args?: Record<string, unknown>,
  ) => {
    const core = await import("@tauri-apps/api/core");
    return core.invoke<Answer>(name, args);
  };
  return {
    read: () => invoke("card_text_status"),
    chooseDetail: (detail) => invoke("card_text_choose_detail", { detail }),
    treatAsShared: (on) => invoke("card_text_treat_as_shared", { on }),
    onStatus: (callback, onSubscribed) =>
      onDesktopEvent("heem-card-text:status", callback, onSubscribed),
    needsNewSignIn: () => invoke("cards_need_new_sign_in"),
  };
}

/** In memory, for a browser. */
export function fakeCardTextApi(
  start: Partial<CardTextStatus> & { needsNewSignIn?: boolean } = {},
): CardTextApi {
  const { needsNewSignIn = false, ...given } = start;
  let status: CardTextStatus = {
    detailWhileShared: "who",
    treatedAsShared: false,
    noticing: "always",
    ...given,
  };
  const listeners = new Set<(status: CardTextStatus) => void>();
  const set = async (change: Partial<CardTextStatus>) => {
    status = { ...status, ...change };
    for (const listener of listeners) listener(status);
  };
  return {
    read: async () => status,
    chooseDetail: (detailWhileShared) => set({ detailWhileShared }),
    treatAsShared: (treatedAsShared) => set({ treatedAsShared }),
    onStatus(callback, onSubscribed) {
      listeners.add(callback);
      onSubscribed?.();
      return () => {
        listeners.delete(callback);
      };
    },
    needsNewSignIn: async () => needsNewSignIn,
  };
}

export const cardDetailOptions: { value: CardDetail; label: string }[] = [
  { value: "who", label: "Who and which app" },
  { value: "new_notification", label: "Only “New notification”" },
  { value: "nothing", label: "Nothing until sharing stops" },
  { value: "everything", label: "Everything" },
];

/** What this computer does by itself, in plain words. */
export const noticingWords: Record<CardTextStatus["noticing"], string> = {
  always:
    "This computer notices by itself that you share or record your screen.",
  mostly:
    "This computer mostly notices by itself that you share your screen. Turn on the switch before a call to be sure.",
  rarely:
    "This computer cannot notice that you share your screen. Turn on the switch before a call.",
  never:
    "This computer cannot notice that you share your screen. Turn on the switch before a call.",
};
