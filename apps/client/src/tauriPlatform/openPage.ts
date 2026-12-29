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
export async function openPage(url: string | Promise<string>): Promise<void> {
  const address = await url;
  await (isPhone() ? openUrl(address) : openCardPage(address));
}

export const openEmailInMail = (
  messageIdHeader: string | null,
): Promise<void> => invoke("open_email_in_mail", { messageIdHeader });
