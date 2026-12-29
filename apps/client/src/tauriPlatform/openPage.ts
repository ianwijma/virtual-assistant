import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import { isPhone } from "./isPhone";

/** The app's own command (`open_page.rs`), on a computer and on the phone. */
export const openCardPage = (url: string): Promise<void> =>
  invoke("open_page", { url });

/**
 * The person's browser. The desktop opens it itself: the opener plugin is the
 * phone's only (see `open_page.rs`).
 */
export const openPage = (url: string): Promise<void> =>
  isPhone() ? openUrl(url) : openCardPage(url);

export const openEmailInMail = (
  messageIdHeader: string | null,
): Promise<void> => invoke("open_email_in_mail", { messageIdHeader });
