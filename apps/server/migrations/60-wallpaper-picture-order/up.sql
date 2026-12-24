-- The place of a picture in its gallery, so an admin can put the pictures in
-- any order. It replaces the row order.

-- Lower is shown earlier. Only the order counts: the numbers may have gaps, and
-- they differ within a gallery. The server always sets it; the default is there
-- only because SQLite asks for one when a column is added.
ALTER TABLE wallpaper_pictures ADD COLUMN picture_position INTEGER NOT NULL DEFAULT 0;

-- The pictures there are now keep the order they are shown in.
UPDATE wallpaper_pictures SET picture_position = rowid;

-- The new index also finds the pictures of a gallery, so the old one goes.
DROP INDEX wallpaper_pictures_by_gallery;
CREATE UNIQUE INDEX wallpaper_pictures_in_order
    ON wallpaper_pictures (gallery_id, picture_position);
