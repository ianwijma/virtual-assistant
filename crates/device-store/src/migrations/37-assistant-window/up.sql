-- What a person chose about the assistant's own window on this computer. A
-- choice without a row is what it starts as.

-- The choices about the window as a whole: one row at most.
CREATE TABLE assistant_window_choices (
    only_row INTEGER PRIMARY KEY CHECK (only_row = 1),
    -- What closing the window does during a conversation: it becomes the bar,
    -- the conversation goes on without a window, or it ends.
    closing_choice TEXT NOT NULL CHECK (closing_choice IN ('bar', 'goes_on', 'ends')),
    -- Whether the bar shows the words the assistant says.
    words_in_bar INTEGER NOT NULL CHECK (words_in_bar IN (0, 1))
);

-- The sizes of the window: a row for each size that was chosen or used.
CREATE TABLE assistant_window_sizes (
    size_name TEXT PRIMARY KEY CHECK (size_name IN ('bar', 'small', 'large')),
    -- Whether the window stays on top of other windows in this size.
    stays_on_top INTEGER NOT NULL CHECK (stays_on_top IN (0, 1)),
    -- When a person last chose this size, in milliseconds since 1970. NULL when
    -- never. The newest is the size the window opens in.
    last_used_at INTEGER
);
