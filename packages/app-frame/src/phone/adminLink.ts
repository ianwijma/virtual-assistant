import type { AdminLinkCreated, Bridge } from "@heem/bridge";

/** How long to wait for the server to make the link. */
const WAIT_MS = 10_000;

export type OpenAdminResult = { ok: true } | { ok: false; error: string };

/** No link came, with the words for the person. */
class NoLink extends Error {}

/** The link came, and is not wanted any more. */
class NotWanted extends Error {}

/**
 * Asks the server for a one-time admin link. Rejects with `NoLink` when it says
 * no, and with `NotWanted` when `mayOpen` does once the link is there.
 */
async function askForLink(
  bridge: Bridge,
  page?: string,
  mayOpen?: () => boolean,
): Promise<string> {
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
      throw new NoLink("The server did not answer in time.");
    }
    if (reply.type === "permission.denied") {
      throw new NoLink("You are not allowed to open the admin panel.");
    }
    if (reply.type !== "admin_link.created") {
      throw new NoLink("The server could not make the admin link.");
    }
    if (mayOpen && !mayOpen()) throw new NotWanted();
    const { url } = reply.body as AdminLinkCreated;
    // The address ends with `#admin_link=...`: the page goes after it.
    return page === undefined ? url : `${url}&page=${encodeURIComponent(page)}`;
  } finally {
    clearTimeout(timer);
  }
}

/**
 * Ask the server for a one-time admin link and open it with `openUrl`
 * (injected, so no Tauri plugin is imported here). A refusal, a denial or no
 * answer in 10 seconds gives a short error and opens nothing. `page` names the
 * page to open there by its address, such as `feedback/<report key>`.
 *
 * `openUrl` is called at once, before the link is there: a browser opens a tab
 * only at the touch itself. So call this in the touch too.
 *
 * `mayOpen` is asked right before the address is used, since the person may have
 * done something else meanwhile. When it says no, nothing opens, and that is no
 * error.
 */
export async function openAdminPanel(
  bridge: Bridge,
  openUrl: (url: Promise<string>) => Promise<void>,
  page?: string,
  mayOpen?: () => boolean,
): Promise<OpenAdminResult> {
  const link = askForLink(bridge, page, mayOpen);
  // `openUrl` may fail before it waits for the link.
  link.catch(() => {});
  try {
    await openUrl(link);
    return { ok: true };
  } catch (error) {
    if (error instanceof NotWanted) return { ok: true };
    return {
      ok: false,
      error:
        error instanceof NoLink
          ? error.message
          : "The admin panel could not be opened.",
    };
  }
}
