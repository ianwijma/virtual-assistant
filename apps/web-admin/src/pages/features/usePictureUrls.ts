import { useEffect, useRef, useState } from "react";
import type { WallpaperPicture } from "./features";

const nothingHeld = () => ({
  urls: new Map<string, string>(),
  asked: new Set<string>(),
});

/**
 * The address of each of these pictures: its own, or an object URL of its
 * file, which `read` gets when the page does not have it. Empty until the file
 * is there. The object URLs are revoked when the page closes.
 */
export function usePictureUrls(
  pictures: WallpaperPicture[],
  read: (pictureKey: string) => Promise<Blob | undefined>,
): (picture: WallpaperPicture) => string {
  const held = useRef(nothingHeld());
  const [, setArrived] = useState(0);
  useEffect(
    () => () => {
      for (const url of held.current.urls.values()) URL.revokeObjectURL(url);
      held.current = nothingHeld();
    },
    [],
  );
  useEffect(() => {
    const mine = held.current;
    for (const { pictureKey, src, file } of pictures) {
      if (src !== undefined || mine.asked.has(pictureKey)) continue;
      mine.asked.add(pictureKey);
      (file ? Promise.resolve(file) : read(pictureKey)).then(
        (blob) => {
          // The page closed in the meantime: nothing would revoke it.
          if (held.current !== mine || !blob) return;
          mine.urls.set(pictureKey, URL.createObjectURL(blob));
          setArrived((count) => count + 1);
        },
        () => mine.asked.delete(pictureKey),
      );
    }
  });
  return (picture) =>
    picture.src ?? held.current.urls.get(picture.pictureKey) ?? "";
}
