import { useEffect, useRef, useState } from "react";
import type { WallpaperPicture } from "./features";

/** How long to wait after each failed read; after the last one, no more. */
const RETRY_AFTER_MS = [1_000, 4_000, 16_000];

const nothingHeld = () => ({
  urls: new Map<string, string>(),
  asked: new Set<string>(),
  failures: new Map<string, number>(),
  timers: new Set<number>(),
});

/**
 * The address of each of these pictures: its own, or an object URL of its
 * file, which `read` gets when the page does not have it. Empty until the file
 * is there; a read that gives none is tried a few times more. An object URL is
 * revoked when its picture is no longer among `kept`, the keys of those that
 * can still be shown, and when the page closes.
 */
export function usePictureUrls(
  pictures: WallpaperPicture[],
  kept: ReadonlySet<string>,
  read: (pictureKey: string) => Promise<Blob | undefined>,
): (picture: WallpaperPicture) => string {
  const held = useRef(nothingHeld());
  const [, setArrived] = useState(0);
  useEffect(
    () => () => {
      for (const url of held.current.urls.values()) URL.revokeObjectURL(url);
      for (const timer of held.current.timers) window.clearTimeout(timer);
      held.current = nothingHeld();
    },
    [],
  );
  useEffect(() => {
    const mine = held.current;
    for (const pictureKey of mine.asked) {
      if (kept.has(pictureKey)) continue;
      const url = mine.urls.get(pictureKey);
      if (url !== undefined) URL.revokeObjectURL(url);
      mine.urls.delete(pictureKey);
      mine.asked.delete(pictureKey);
      mine.failures.delete(pictureKey);
    }
    for (const { pictureKey, src, file } of pictures) {
      if (src !== undefined || mine.asked.has(pictureKey)) continue;
      mine.asked.add(pictureKey);
      // It stays marked as asked while it waits, so no render asks sooner.
      const tryLater = () => {
        const failures = mine.failures.get(pictureKey) ?? 0;
        const wait = RETRY_AFTER_MS[failures];
        if (held.current !== mine || wait === undefined) return;
        mine.failures.set(pictureKey, failures + 1);
        const timer = window.setTimeout(() => {
          mine.timers.delete(timer);
          mine.asked.delete(pictureKey);
          setArrived((count) => count + 1);
        }, wait);
        mine.timers.add(timer);
      };
      (file ? Promise.resolve(file) : read(pictureKey)).then((blob) => {
        if (!blob) return tryLater();
        // The page closed or the picture went in the meantime: nothing
        // would revoke it.
        if (held.current !== mine) return;
        if (!mine.asked.has(pictureKey) || mine.urls.has(pictureKey)) return;
        mine.urls.set(pictureKey, URL.createObjectURL(blob));
        setArrived((count) => count + 1);
      }, tryLater);
    }
  });
  return (picture) =>
    picture.src ?? held.current.urls.get(picture.pictureKey) ?? "";
}
