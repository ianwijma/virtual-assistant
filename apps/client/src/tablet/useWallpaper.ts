import type { Bridge } from "@heem/bridge";

/** The wallpaper the idle screen shows. */
export type Wallpaper = { url?: string };

/**
 * The wallpaper assigned to this tablet.
 *
 * TODO: a fake for now, with no wallpaper. The client has no way to read it:
 * there is no `device_copy.wallpaper_*` message. It needs one in
 * `crates/protocol` (`device_copy.rs`), the desktop core folding the
 * `gallery.*` events and the `wallpaper_gallery_id` setting, and the picture
 * bytes read like `device_copy.person_photo_read`
 * (from `GET /wallpapers/pictures/{id}`).
 */
export function useWallpaper(_bridge: Bridge): Wallpaper {
  return {};
}
