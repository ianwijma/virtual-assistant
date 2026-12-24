// The pure edits of the Wallpapers page's draft, for the page and for its save.

import type {
  WallpaperGalleries,
  WallpaperGallery,
  WallpaperPicture,
} from "./features";

/**
 * `value` without a gallery that was removed at once. A device, or all
 * household devices, that was moved to it here and is not saved yet goes back
 * to the gallery `saved` has it in: the person did not take it from there.
 */
export function withoutGallery(
  value: WallpaperGalleries,
  saved: WallpaperGalleries,
  galleryKey: string,
): WallpaperGalleries {
  const removed = value.galleries.find((one) => one.galleryKey === galleryKey);
  const galleries = value.galleries.filter(
    (one) => one.galleryKey !== galleryKey,
  );
  if (!removed) return { ...value, galleries };
  return {
    ...value,
    galleries: galleries.map((gallery) => {
      const was = saved.galleries.find(
        (one) => one.galleryKey === gallery.galleryKey,
      );
      if (!was) return gallery;
      const allHouseholdDevices =
        gallery.allHouseholdDevices ||
        (removed.allHouseholdDevices && was.allHouseholdDevices);
      const back = was.deviceKeys.filter((key) =>
        removed.deviceKeys.includes(key),
      );
      if (back.length === 0) return { ...gallery, allHouseholdDevices };
      const wanted = new Set([...gallery.deviceKeys, ...back]);
      // In the saved order when that is all of them, so it counts as no change.
      const asSaved = was.deviceKeys.filter((key) => wanted.has(key));
      const deviceKeys =
        asSaved.length === wanted.size
          ? asSaved
          : value.householdDevices
              .map((device) => device.deviceKey)
              .filter((key) => wanted.has(key));
      return { ...gallery, deviceKeys, allHouseholdDevices };
    }),
  };
}

/**
 * The pictures in the order of `keys`. A picture that `keys` does not name
 * keeps its place, such as a new one that could not be added.
 */
export function inOrder(
  pictures: WallpaperPicture[],
  keys: string[],
): WallpaperPicture[] {
  const ordered = keys.flatMap(
    (key) => pictures.find((one) => one.pictureKey === key) ?? [],
  );
  const named = new Set(ordered);
  return pictures.map((picture) =>
    named.has(picture) ? (ordered.shift() ?? picture) : picture,
  );
}

const has = (pictures: WallpaperPicture[], pictureKey: string) =>
  pictures.some((one) => one.pictureKey === pictureKey);

/**
 * Whether the person put the pictures in another order than the save gives by
 * itself: the saved ones as they were, then the new ones as they are sent.
 */
export function isReordered(
  saved: WallpaperPicture[],
  draft: WallpaperPicture[],
): boolean {
  const byItself = [
    ...saved.filter((one) => has(draft, one.pictureKey)),
    ...draft.filter((one) => !has(saved, one.pictureKey)),
  ];
  return byItself.some((one, at) => one.pictureKey !== draft[at]?.pictureKey);
}

/** Whether a picture was added or removed between the two. The order is no matter. */
export function hasOtherPictures(
  before: WallpaperPicture[],
  now: WallpaperPicture[],
): boolean {
  return (
    before.length !== now.length ||
    before.some((one) => !has(now, one.pictureKey))
  );
}

/**
 * The saved value and the draft with one gallery's pictures as the server has
 * them now. In the draft the new order is dropped; what the person removed or
 * added there and did not save yet stays so, and so does every other edit.
 * A gallery that is gone goes from both.
 */
export function withPicturesNow(
  saved: WallpaperGalleries,
  draft: WallpaperGalleries,
  now: WallpaperGalleries,
  galleryKey: string,
): { saved: WallpaperGalleries; draft: WallpaperGalleries } {
  const find = (value: WallpaperGalleries) =>
    value.galleries.find((one) => one.galleryKey === galleryKey);
  const current = find(now);
  if (!current) {
    return {
      saved: withoutGallery(saved, saved, galleryKey),
      draft: withoutGallery(draft, saved, galleryKey),
    };
  }
  const was = find(saved)?.pictures ?? [];
  const mine = find(draft)?.pictures ?? [];
  const setPictures = (
    value: WallpaperGalleries,
    pictures: WallpaperPicture[],
  ): WallpaperGalleries => ({
    ...value,
    galleries: value.galleries.map(
      (one): WallpaperGallery =>
        one.galleryKey === galleryKey ? { ...one, pictures } : one,
    ),
  });
  const isRemovedHere = ({ pictureKey }: WallpaperPicture) =>
    has(was, pictureKey) && !has(mine, pictureKey);
  return {
    saved: setPictures(saved, current.pictures),
    draft: setPictures(draft, [
      ...current.pictures.filter((one) => !isRemovedHere(one)),
      ...mine.filter((one) => one.file !== undefined),
    ]),
  };
}
