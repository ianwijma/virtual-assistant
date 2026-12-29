import { onBackButtonPress } from "@tauri-apps/api/app";

/** Android's back button. While nobody listens, the system's own back runs. */
export function onBackButton(listener: () => void): () => void {
  let live = true;
  let unregister: (() => Promise<void>) | undefined;
  onBackButtonPress(listener)
    .then((registered) => {
      if (live) unregister = () => registered.unregister();
      else void registered.unregister();
    })
    .catch(() => {});
  return () => {
    live = false;
    void unregister?.();
  };
}
