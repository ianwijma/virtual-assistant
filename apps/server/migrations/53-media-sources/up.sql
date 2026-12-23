-- The media sources (OpenSubsonic servers, Jellyfin servers and YouTube) that an
-- admin has connected. One row per source. Secrets are not here: they are in the
-- vault, by `source_id`.
CREATE TABLE media_sources (
    -- A random id made by the server.
    source_id TEXT PRIMARY KEY,
    -- `opensubsonic`, `jellyfin` or `youtube`.
    source_kind TEXT NOT NULL CHECK (source_kind IN ('opensubsonic', 'jellyfin', 'youtube')),
    -- The name shown in the admin panel and to the assistant.
    display_name TEXT NOT NULL,
    -- The server's address. NULL for YouTube.
    base_url TEXT,
    -- The user name used to sign in. NULL for YouTube.
    account_name TEXT,
    -- The user's id on a Jellyfin server.
    remote_user_id TEXT,
    -- The admin who connected the source.
    connected_by_person_id TEXT,
    -- When the source was connected, in milliseconds since 1970.
    connected_at INTEGER NOT NULL
);

-- YouTube is one key for the whole install, so there is at most one.
CREATE UNIQUE INDEX media_sources_one_youtube ON media_sources (source_kind)
    WHERE source_kind = 'youtube';
