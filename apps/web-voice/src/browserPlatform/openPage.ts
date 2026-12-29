/**
 * Opens a tab at the touch itself: a browser blocks one that opens later.
 * `noopener`: the new tab gets nothing of what this one stored. The browser then
 * does not say whether it opened, so this never rejects.
 */
export async function openPage(url: string): Promise<void> {
  window.open(url, "_blank", "noopener");
}
