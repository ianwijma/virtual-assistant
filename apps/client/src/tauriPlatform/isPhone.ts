/** True in the Tauri app on an Android phone. The browser is never "the phone". */
export function isPhone(): boolean {
  return (
    typeof window !== "undefined" &&
    "__TAURI_INTERNALS__" in window &&
    /Android/i.test(navigator.userAgent)
  );
}
