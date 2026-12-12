-- The photo of a person, kept on the device so it can be shown offline. The
-- image is a private file in the `person_photos` folder next to the database;
-- the row holds its file and its metadata.
CREATE TABLE person_photos (
    -- The person the photo belongs to.
    person_id TEXT PRIMARY KEY NOT NULL,
    -- The media type of the photo, such as image/jpeg.
    content_type TEXT NOT NULL,
    -- The file of the photo, in the `person_photos` folder.
    file_name TEXT NOT NULL,
    -- The size of the file, in bytes.
    byte_size INTEGER NOT NULL,
    -- When it was fetched, in milliseconds since 1970.
    fetched_at_ms INTEGER NOT NULL
);
