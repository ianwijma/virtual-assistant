-- What an approval shows for a tool without a read-back of its own: the
-- tool's description as the heading, and one row per value of the call.

-- The description of the waiting tool, the heading of the approval's view.
-- Null when the tool reads the call back itself. The rows are made again
-- from tool_arguments_json, so they are not kept here.
ALTER TABLE approval_waiting_tool_calls ADD COLUMN tool_description TEXT;

-- The name of the assistant that asked, as it was when it asked: the head
-- line "Juno asks" stays the same when the item is posted after a restart,
-- or the assistant is renamed. SQLite needs the default to add the column.
ALTER TABLE approval_waiting_tool_calls ADD COLUMN asking_assistant_name TEXT NOT NULL DEFAULT '';

-- The view an approval item shows, kept with the item so it survives a restart.
CREATE TABLE notification_approval_views (
    notification_id TEXT PRIMARY KEY REFERENCES notifications (notification_id) ON DELETE CASCADE,
    -- The name of the assistant that asks, for the head line "Juno asks".
    assistant_name TEXT NOT NULL,
    -- The tool's technical name, such as notifications.send.
    tool_name TEXT NOT NULL,
    -- What the tool does, shown as the heading.
    tool_description TEXT NOT NULL
);

-- One row of an approval's view: an argument's name. Its values are in
-- notification_approval_view_values.
CREATE TABLE notification_approval_view_rows (
    notification_id TEXT NOT NULL
        REFERENCES notification_approval_views (notification_id) ON DELETE CASCADE,
    -- The place of the row in the view, from 0.
    row_position INTEGER NOT NULL,
    row_label TEXT NOT NULL,
    -- 1 when the label is the argument's exact name, because two names read the same.
    label_is_exact_name INTEGER NOT NULL,
    PRIMARY KEY (notification_id, row_position)
);

-- One value of a row: the call's text, or a placeholder word such as "Empty".
CREATE TABLE notification_approval_view_values (
    notification_id TEXT NOT NULL,
    row_position INTEGER NOT NULL,
    -- The place of the value in its row, from 0.
    value_position INTEGER NOT NULL,
    -- text or placeholder.
    value_kind TEXT NOT NULL,
    value_text TEXT NOT NULL,
    PRIMARY KEY (notification_id, row_position, value_position),
    FOREIGN KEY (notification_id, row_position)
        REFERENCES notification_approval_view_rows (notification_id, row_position) ON DELETE CASCADE
);
