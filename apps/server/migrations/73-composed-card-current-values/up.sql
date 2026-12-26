-- The values a composed card holds now, once the assistant changed some: all of
-- them, as JSON, as the assistant gave them. A next change is checked against
-- these. Null while the card still holds the values of its `card_text`. What a
-- person entered on the card is never here.

ALTER TABLE composed_cards ADD COLUMN current_values TEXT;
