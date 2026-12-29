import { openAdminPanel } from "@heem/app-frame/phone";
import type { Bridge } from "@heem/bridge";
import { invoke } from "@tauri-apps/api/core";

/**
 * Opens a page of the admin panel in the browser of this computer, by its
 * address. Gives why that failed.
 */
export async function openPanelPageHere(
  bridge: Bridge,
  page: string,
): Promise<string | undefined> {
  const result = await openAdminPanel(
    bridge,
    async (url) => invoke("open_page", { url: await url }),
    page,
  );
  return result.ok ? undefined : result.error;
}
