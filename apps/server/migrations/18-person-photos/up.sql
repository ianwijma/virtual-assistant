-- The photo of a person, at most one. The picture is a file in the data
-- folder, under `photos/`; this row says which file and what it is.

CREATE TABLE person_photos (
    -- The person the photo belongs to.
    person_id TEXT PRIMARY KEY REFERENCES people (person_id),
    -- The name of the file in the `photos/` folder of the data folder.
    photo_file_name TEXT NOT NULL,
    -- The type of the picture: `image/jpeg`, `image/png` or `image/webp`.
    media_type TEXT NOT NULL,
    -- The size of the file in bytes.
    byte_size INTEGER NOT NULL,
    -- When the photo was uploaded, in milliseconds since 1970.
    uploaded_at INTEGER NOT NULL
);
