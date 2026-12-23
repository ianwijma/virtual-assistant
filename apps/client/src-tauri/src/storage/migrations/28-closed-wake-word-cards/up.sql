-- The "new wake word" cards a person closed on this device, so they do not come
-- back. One row per wake word whose card was closed; no row means the card is
-- shown. Kept on the device only.

CREATE TABLE closed_wake_word_cards (
    -- The wake word as spoken, such as "Juno".
    wake_word_phrase TEXT PRIMARY KEY NOT NULL,
    -- When the person closed the card, in milliseconds since 1970.
    closed_at INTEGER NOT NULL
) WITHOUT ROWID;
