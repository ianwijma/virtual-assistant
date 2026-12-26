/**
 * Hear an event of the desktop app. `onSubscribed` is called once the
 * subscription stands, so a read after it misses no change. Returns the way to
 * stop listening.
 */
export function onDesktopEvent<Payload>(
  event: string,
  callback: (payload: Payload) => void,
  onSubscribed?: () => void,
): () => void {
  let stopped = false;
  let stop: (() => void) | undefined;
  import("@tauri-apps/api/event")
    .then(({ listen }) =>
      listen<Payload>(event, (heard) => callback(heard.payload)),
    )
    .then((unlisten) => {
      if (stopped) unlisten();
      else {
        stop = unlisten;
        onSubscribed?.();
      }
    });
  return () => {
    stopped = true;
    stop?.();
  };
}
