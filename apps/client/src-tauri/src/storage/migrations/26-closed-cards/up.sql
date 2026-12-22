-- The cards a person closed on this device, so they do not come back. One row
-- per closed card; no row means the card is shown. Kept on the device only.

CREATE TABLE closed_cards (
    -- The name of the card, such as "voice_enrolment".
    card_name TEXT PRIMARY KEY NOT NULL,
    -- When the person closed it, in milliseconds since 1970.
    closed_at INTEGER NOT NULL
) WITHOUT ROWID;
