/**
 * Android's back button, as the Escape the screens already close on. It can be
 * cancelled, so whoever closes one level on it stops the ones below.
 */
export function pressEscape(): void {
  document.dispatchEvent(
    new KeyboardEvent("keydown", {
      key: "Escape",
      bubbles: true,
      cancelable: true,
    }),
  );
}
