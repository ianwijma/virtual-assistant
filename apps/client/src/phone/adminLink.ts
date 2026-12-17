import type { AdminLinkCreated, Bridge } from "@heem/bridge";

/** How long to wait for the server to make the link. */
const WAIT_MS = 10_000;

export type OpenAdminResult = { ok: true } | { ok: false; error: string };

/**
 * Ask the server for a one-time admin link and open it with `openUrl`
 * (injected, so no Tauri plugin is imported here). A refusal, a denial or no
 * answer in 10 seconds gives a short error and opens nothing.
 */
export async function openAdminPanel(
  bridge: Bridge,
  openUrl: (url: string) => Promise<void>,
): Promise<OpenAdminResult> {
  let timer: ReturnType<typeof setTimeout> | undefined;
  try {
    const timeout = new Promise<"timeout">((resolve) => {
      timer = setTimeout(() => resolve("timeout"), WAIT_MS);
    });
    const reply = await Promise.race([
      bridge.request("admin_link.create", {}),
      timeout,
    ]);
    if (reply === "timeout") {
      return { ok: false, error: "The server did not answer in time." };
    }
    if (reply.type === "permission.denied") {
      return {
        ok: false,
        error: "You are not allowed to open the admin panel.",
      };
    }
    if (reply.type !== "admin_link.created") {
      return { ok: false, error: "The server could not make the admin link." };
    }
    await openUrl((reply.body as AdminLinkCreated).url);
    return { ok: true };
  } catch {
    return { ok: false, error: "The admin panel could not be opened." };
  } finally {
    clearTimeout(timer);
  }
}
