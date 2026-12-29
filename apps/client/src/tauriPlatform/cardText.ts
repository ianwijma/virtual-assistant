import type { CardTextApi } from "@heem/app-frame/platform";
import { onDesktopEvent } from "./desktopEvent";

/** The commands of apps/client/src-tauri/src/card_text. */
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
