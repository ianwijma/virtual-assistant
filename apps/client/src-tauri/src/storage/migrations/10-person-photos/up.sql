-- The photo of a person, kept on the device so it can be shown offline.
CREATE TABLE person_photos (
    -- The person the photo belongs to.
    person_id TEXT PRIMARY KEY NOT NULL,
    -- The media type of the photo, such as image/jpeg.
    content_type TEXT NOT NULL,
    -- The photo as the server sent it.
    photo_bytes BLOB NOT NULL,
    -- When it was fetched, in milliseconds since 1970.
    fetched_at INTEGER NOT NULL
);
