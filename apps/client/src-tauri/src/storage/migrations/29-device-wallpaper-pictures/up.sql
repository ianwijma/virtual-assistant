-- A wallpaper picture kept on this device, so the idle screen shows it while
-- home cannot be reached. One row is one picture of the gallery assigned to
-- this device. The picture is a private file in the `wallpapers` folder next to
-- the database; the row holds its file and its metadata. Emptied with the sync
-- state at sign-out.
CREATE TABLE device_wallpaper_pictures (
    -- The picture, as the server names it.
    picture_id TEXT PRIMARY KEY NOT NULL,
    -- The gallery the picture was kept for.
    gallery_id TEXT NOT NULL,
    -- The media type of the picture, such as image/jpeg.
    media_type TEXT,
    -- The file of the picture, in the `wallpapers` folder.
    picture_file_name TEXT NOT NULL,
    -- When the picture was kept, in milliseconds since 1970.
    kept_at_ms INTEGER NOT NULL
);
