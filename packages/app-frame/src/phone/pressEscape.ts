/**
 * Android's back button, as the Escape the screens already close on. It comes
 * from where the focus is, as a key press does, so an open part such as a
 * dangerous action takes it first. It can be cancelled, so whoever closes one
 * level on it stops the ones below.
 */
export function pressEscape(): void {
  (document.activeElement ?? document).dispatchEvent(
    new KeyboardEvent("keydown", {
      key: "Escape",
      bubbles: true,
      cancelable: true,
    }),
  );
}
