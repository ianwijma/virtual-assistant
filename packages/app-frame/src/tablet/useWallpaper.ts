import type {
  Bridge,
  DeviceWallpaper,
  DeviceWallpaperPictureBytes,
} from "@heem/bridge";
import { useEffect, useState } from "react";

/** The wallpaper the idle screen shows. */
export type Wallpaper = { url?: string };

/** The picture on show, and when it appeared on the page's own clock. */
type PictureOnShow = { pictureId: string; since: number };

function showNow(pictureId: string): PictureOnShow {
  return { pictureId, since: performance.now() };
}

function pictureUrlOf(body: DeviceWallpaperPictureBytes): string | undefined {
  if (body.picture_base64 === undefined) return undefined;
  const text = atob(body.picture_base64);
  const bytes = new Uint8Array(text.length);
  for (let i = 0; i < text.length; i++) bytes[i] = text.charCodeAt(i);
  return URL.createObjectURL(
    new Blob([bytes], { type: body.media_type ?? "image/jpeg" }),
  );
}

/**
 * The wallpaper assigned to this tablet. The gallery is read from the core
 * (`device_copy.wallpaper_read`) and read again on
 * `device_copy.wallpaper_changed`. The picture changes every
 * `change_every_minutes`, in the order of the gallery. A new order leaves the
 * picture on show until its time is up. A picture address is an object URL,
 * freed when the picture is replaced or the hook ends.
 */
export function useWallpaper(bridge: Bridge): Wallpaper {
  const [gallery, setGallery] = useState<DeviceWallpaper["gallery"]>();
  const [onShow, setOnShow] = useState<PictureOnShow>();
  const [url, setUrl] = useState<string>();

  useEffect(() => {
    let stopped = false;
    // It rejects when the bridge is closed.
    const read = () => {
      bridge
        .request("device_copy.wallpaper_read", {})
        .then((answer) => {
          if (!stopped) setGallery((answer.body as DeviceWallpaper).gallery);
        })
        .catch((error) => console.warn("wallpaper: could not read", error));
    };
    read();
    const stop = bridge.on("device_copy.wallpaper_changed", read);
    return () => {
      stopped = true;
      stop();
    };
  }, [bridge]);

  // A new version of the gallery: the picture on show stays, with its time, when
  // it is still there. Otherwise the first one shows from now.
  useEffect(() => {
    const pictures = gallery?.pictures ?? [];
    setOnShow((now) => {
      if (pictures.some((picture) => picture.picture_id === now?.pictureId)) {
        return now;
      }
      const first = pictures[0];
      return first && showNow(first.picture_id);
    });
  }, [gallery]);

  // When its time is up, the picture after it in the order of now follows.
  useEffect(() => {
    const pictures = gallery?.pictures ?? [];
    const everyMinutes = gallery?.change_every_minutes ?? 0;
    if (!onShow || pictures.length < 2 || everyMinutes <= 0) return;
    const place = pictures.findIndex(
      (picture) => picture.picture_id === onShow.pictureId,
    );
    const next = pictures[(place + 1) % pictures.length];
    if (place < 0 || !next) return;
    const timer = setTimeout(
      () => setOnShow(showNow(next.picture_id)),
      Math.max(0, onShow.since + everyMinutes * 60_000 - performance.now()),
    );
    return () => clearTimeout(timer);
  }, [gallery, onShow]);

  const pictureId = onShow?.pictureId;
  useEffect(() => {
    if (pictureId === undefined) {
      setUrl(undefined);
      return;
    }
    let stopped = false;
    let made: string | undefined;
    (async () => {
      const answer = await bridge.request(
        "device_copy.wallpaper_picture_read",
        {
          picture_id: pictureId,
        },
      );
      const next = pictureUrlOf(answer.body as DeviceWallpaperPictureBytes);
      if (stopped) {
        if (next) URL.revokeObjectURL(next);
        return;
      }
      made = next;
      setUrl(next);
    })().catch((error) => console.warn("wallpaper: no picture", error));
    return () => {
      stopped = true;
      if (made) URL.revokeObjectURL(made);
    };
  }, [bridge, pictureId]);

  return { url };
}
