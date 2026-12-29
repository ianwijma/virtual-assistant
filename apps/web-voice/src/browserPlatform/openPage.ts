/**
 * Opens a tab at the touch itself: a browser blocks one that opens later. The
 * new tab gets nothing of what this one stored.
 *
 * An address that is still on its way gets an empty tab first. When it does not
 * come, that tab closes and this rejects. A browser that gives no tab shows the
 * page in this one.
 */
export async function openPage(url: string | Promise<string>): Promise<void> {
  if (typeof url === "string") {
    // The browser does not say whether this opened, so it never rejects.
    window.open(url, "_blank", "noopener");
    return;
  }
  // `noopener` would give nothing to send to the address.
  const tab = window.open("", "_blank");
  if (tab) cutLoose(tab);
  try {
    const address = await url;
    if (tab) tab.location.replace(address);
    else window.location.assign(address);
  } catch (error) {
    tab?.close();
    throw error;
  }
}

/** What `noopener` does: no way back to this tab, and no copy of its storage. */
function cutLoose(tab: Window) {
  try {
    // The browser copied this tab's into it. The panel has the same address, and
    // would find there who was signed in to a panel in this tab before.
    tab.sessionStorage.clear();
  } catch {
    // A browser that blocks the storage copied nothing.
  }
  tab.opener = null;
}
