-- What an approval shows for a tool without a read-back of its own: the
-- tool's description as the heading, and one row per value of the call.

-- The description of the waiting tool, the heading of the approval's view.
-- Null when the tool reads the call back itself. The rows are made again
-- from tool_arguments_json, so they are not kept here.
ALTER TABLE approval_waiting_tool_calls ADD COLUMN tool_description TEXT;

-- The view an approval item shows, kept with the item so it survives a restart.
CREATE TABLE notification_approval_views (
    notification_id TEXT PRIMARY KEY REFERENCES notifications (notification_id) ON DELETE CASCADE,
    -- The tool's technical name, such as notifications.send.
    tool_name TEXT NOT NULL,
    -- What the tool does, shown as the heading.
    tool_description TEXT NOT NULL
);

-- One row of an approval's view: an argument's readable name and its value as plain text.
CREATE TABLE notification_approval_view_rows (
    notification_id TEXT NOT NULL
        REFERENCES notification_approval_views (notification_id) ON DELETE CASCADE,
    -- The place of the row in the view, from 0.
    row_position INTEGER NOT NULL,
    row_label TEXT NOT NULL,
    row_value TEXT NOT NULL,
    PRIMARY KEY (notification_id, row_position)
);
