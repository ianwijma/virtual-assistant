-- How close something was, for the decisions of the summoning log that compare: how well a
-- wake word was heard, also when it was just not heard, and how alike a voice was.
CREATE TABLE summoning_decision_scores (
    decision_id INTEGER PRIMARY KEY NOT NULL
        REFERENCES summoning_decisions (decision_id) ON DELETE CASCADE,
    -- How close it was, in hundredths.
    score_percent INTEGER NOT NULL CHECK (score_percent BETWEEN 0 AND 100),
    -- The lowest score that was enough then, in hundredths.
    needed_percent INTEGER NOT NULL CHECK (needed_percent BETWEEN 0 AND 100),
    -- The few words that were compared with the wake word. Null for a voice, and once the
    -- words are 30 days old.
    heard_words TEXT
);

CREATE INDEX summoning_decision_scores_with_words ON summoning_decision_scores (decision_id)
    WHERE heard_words IS NOT NULL;

-- 1 when the card was made in a spoken turn: the reply to its button is then spoken too. The
-- cards from before this count as typed.
ALTER TABLE composed_cards ADD COLUMN made_in_spoken_turn INTEGER NOT NULL DEFAULT 0
    CHECK (made_in_spoken_turn IN (0, 1));
