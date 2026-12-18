import type {
  Bridge,
  DeviceWallpaper,
  DeviceWallpaperPictureBytes,
} from "@heem/bridge";
import { useEffect, useState } from "react";

/** The wallpaper the idle screen shows. */
export type Wallpaper = { url?: string };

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
 * `change_every_minutes`, in the order of the gallery. A picture address is an
 * object URL, freed when the picture is replaced or the hook ends.
 */
export function useWallpaper(bridge: Bridge): Wallpaper {
  const [gallery, setGallery] = useState<DeviceWallpaper["gallery"]>();
  const [turn, setTurn] = useState(0);
  const [url, setUrl] = useState<string>();

  useEffect(() => {
    let stopped = false;
    const read = async () => {
      const answer = await bridge.request("device_copy.wallpaper_read", {});
      if (!stopped) setGallery((answer.body as DeviceWallpaper).gallery);
    };
    void read();
    const stop = bridge.on("device_copy.wallpaper_changed", () => {
      void read();
    });
    return () => {
      stopped = true;
      stop();
    };
  }, [bridge]);

  const galleryId = gallery?.gallery_id;
  const everyMinutes = gallery?.change_every_minutes ?? 0;
  const pictureCount = gallery?.pictures.length ?? 0;
  useEffect(() => {
    setTurn(0);
    if (galleryId === undefined || pictureCount < 2 || everyMinutes <= 0) {
      return;
    }
    const timer = setInterval(
      () => setTurn((turnNow) => turnNow + 1),
      everyMinutes * 60_000,
    );
    return () => clearInterval(timer);
  }, [galleryId, everyMinutes, pictureCount]);

  const pictureId =
    gallery && gallery.pictures.length > 0
      ? gallery.pictures[turn % gallery.pictures.length]?.picture_id
      : undefined;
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
    })();
    return () => {
      stopped = true;
      if (made) URL.revokeObjectURL(made);
    };
  }, [bridge, pictureId]);

  return { url };
}
