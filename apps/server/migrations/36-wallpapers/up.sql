-- The wallpaper galleries and their pictures, so they survive a restart.

CREATE TABLE wallpaper_galleries (
    -- The gallery's opaque id, made by the server.
    gallery_id TEXT PRIMARY KEY,
    gallery_name TEXT NOT NULL,
    -- How often the picture changes, in minutes.
    change_every_minutes INTEGER NOT NULL DEFAULT 5
        CHECK (change_every_minutes IN (1, 5, 15, 30, 60, 360, 720, 1440)),
    -- 1 when members may add pictures. Admins always may.
    members_may_add INTEGER NOT NULL DEFAULT 0 CHECK (members_may_add IN (0, 1)),
    -- When it was made, in milliseconds since 1970.
    created_at INTEGER NOT NULL
);

CREATE TABLE wallpaper_pictures (
    -- The picture's opaque id, made by the server.
    picture_id TEXT PRIMARY KEY,
    gallery_id TEXT NOT NULL REFERENCES wallpaper_galleries (gallery_id) ON DELETE CASCADE,
    -- The name of the file, as uploaded, in the wallpapers folder of the data folder.
    file_name TEXT NOT NULL,
    -- The type of the picture: `image/jpeg`, `image/png` or `image/webp`.
    media_type TEXT NOT NULL,
    -- The person who added it. Not a reference: the picture stays if the person goes.
    added_by_person_id TEXT NOT NULL,
    -- When it was added, in milliseconds since 1970. The order shown is the row order
    -- (`rowid`): a row is inserted in the transaction that appends its event, so it
    -- follows the household log.
    added_at INTEGER NOT NULL
);

CREATE INDEX wallpaper_pictures_by_gallery ON wallpaper_pictures (gallery_id);
