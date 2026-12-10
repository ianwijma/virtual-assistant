-- The voice and character of an assistant, and its wake phrases.

-- The text-to-speech voice's id. Null means the household's default voice.
ALTER TABLE assistants ADD COLUMN voice_id TEXT;
-- The figure, for example `axolotl`. Null means no figure: a sound wave is shown.
ALTER TABLE assistants ADD COLUMN figure_id TEXT;

-- The phrases that wake an assistant.
CREATE TABLE assistant_wake_phrases (
    assistant_id TEXT NOT NULL REFERENCES assistants (assistant_id) ON DELETE CASCADE,
    -- 1 for the first phrase, then counting up.
    phrase_number INTEGER NOT NULL,
    -- The phrase as the household typed it, for example `hey jeff`.
    phrase_text TEXT NOT NULL,
    PRIMARY KEY (assistant_id, phrase_number)
);

-- Other spellings of a phrase, for an accent the usual spelling fails on.
CREATE TABLE assistant_wake_phrase_spellings (
    assistant_id TEXT NOT NULL,
    phrase_number INTEGER NOT NULL,
    -- 1 for the first other spelling, then counting up.
    spelling_number INTEGER NOT NULL,
    -- The other spelling of the phrase.
    spelling_text TEXT NOT NULL,
    PRIMARY KEY (assistant_id, phrase_number, spelling_number),
    FOREIGN KEY (assistant_id, phrase_number)
        REFERENCES assistant_wake_phrases (assistant_id, phrase_number) ON DELETE CASCADE
);

-- The choice made for each option the figure offers, by name.
CREATE TABLE assistant_figure_choices (
    assistant_id TEXT NOT NULL REFERENCES assistants (assistant_id) ON DELETE CASCADE,
    -- The option, for example `colour`.
    option_name TEXT NOT NULL,
    -- The choice made, for example `gold`.
    choice_name TEXT NOT NULL,
    PRIMARY KEY (assistant_id, option_name)
);
