import {
  isNewKey,
  newKey,
  type WallpaperGalleries,
  type WallpaperGallery,
} from "./features";
import type { KeptEdits } from "./useDraft";
import { inOrder, isReordered } from "./wallpaperEdits";

type GalleryFields = Omit<WallpaperGallery, "galleryKey" | "pictures">;

/** What was edited in one gallery. */
type GalleryEdits = {
  galleryKey: string;
  fields: Partial<GalleryFields>;
  removedPictures: string[];
  /** The stored pictures in their new order. Absent: it is as it was. */
  order?: string[];
};

export type KeptWallpapers = {
  galleries: GalleryEdits[];
  /** New pictures were chosen. Their files cannot be kept. */
  picturesLost: boolean;
};

function fieldsOf(gallery: WallpaperGallery): GalleryFields {
  const { galleryKey: _key, pictures: _pictures, ...fields } = gallery;
  return fields;
}

/** What the browser keeps of the Wallpapers page's draft. */
export const keptWallpaperEdits: KeptEdits<WallpaperGalleries, KeptWallpapers> =
  {
    editsOf(saved, draft) {
      const galleries = draft.galleries.flatMap((now): GalleryEdits[] => {
        const { galleryKey } = now;
        const was = saved.galleries.find(
          (one) => one.galleryKey === galleryKey,
        );
        if (!was)
          return [{ galleryKey, fields: fieldsOf(now), removedPictures: [] }];
        const before: Record<string, unknown> = fieldsOf(was);
        const fields = Object.fromEntries(
          Object.entries(fieldsOf(now)).filter(
            ([name, value]) =>
              JSON.stringify(before[name]) !== JSON.stringify(value),
          ),
        ) as Partial<GalleryFields>;
        const stored = now.pictures.filter((one) => one.file === undefined);
        const left = new Set(stored.map((one) => one.pictureKey));
        const removedPictures = was.pictures
          .map((one) => one.pictureKey)
          .filter((key) => !left.has(key));
        const order = isReordered(was.pictures, stored) ? [...left] : undefined;
        const same =
          Object.keys(fields).length === 0 &&
          removedPictures.length === 0 &&
          order === undefined;
        return same ? [] : [{ galleryKey, fields, removedPictures, order }];
      });
      const picturesLost = draft.galleries.some((gallery) =>
        gallery.pictures.some((one) => one.file !== undefined),
      );
      return galleries.length > 0 || picturesLost
        ? { galleries, picturesLost }
        : undefined;
    },
    putBack(loaded, kept) {
      const devices = new Set(
        loaded.householdDevices.map((one) => one.deviceKey),
      );
      const known = (fields: Partial<GalleryFields>) =>
        fields.deviceKeys
          ? {
              ...fields,
              deviceKeys: fields.deviceKeys.filter((key) => devices.has(key)),
            }
          : fields;
      const edited = loaded.galleries.map((gallery) => {
        const edits = kept.galleries.find(
          (one) => one.galleryKey === gallery.galleryKey,
        );
        if (!edits) return gallery;
        const left = gallery.pictures.filter(
          (one) => !edits.removedPictures.includes(one.pictureKey),
        );
        return {
          ...gallery,
          ...known(edits.fields),
          pictures: edits.order ? inOrder(left, edits.order) : left,
        };
      });
      const made = kept.galleries
        .filter((one) => isNewKey(one.galleryKey))
        .map(
          ({ fields }): WallpaperGallery => ({
            ...(known(fields) as GalleryFields),
            // The count of new keys started again with the page.
            galleryKey: newKey(),
            pictures: [],
          }),
        );
      return { ...loaded, galleries: [...edited, ...made] };
    },
  };
