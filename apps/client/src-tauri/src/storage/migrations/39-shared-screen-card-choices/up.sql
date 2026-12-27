-- What the notification cards of this computer show while the screen is shared.
-- One row at most: without it a card shows who it is from and which application,
-- and the switch is off.

CREATE TABLE shared_screen_card_choices (
    only_row INTEGER PRIMARY KEY CHECK (only_row = 1),
    -- How much a card shows then: "everything", "who", "new_notification" or
    -- "nothing".
    card_detail TEXT NOT NULL,
    -- The switch: 1 when the cards act as if the screen is shared, for a
    -- computer that cannot notice it.
    treated_as_shared INTEGER NOT NULL CHECK (treated_as_shared IN (0, 1)),
    -- When the person last changed one of the two, in milliseconds since 1970.
    changed_at INTEGER NOT NULL
);
