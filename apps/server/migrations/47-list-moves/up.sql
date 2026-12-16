-- The moves of a list between the household log and a person's log.
--
-- A device that was offline while its person moved a list may still push a change of
-- that list to the log the list left. The server finds the move here and writes the
-- change to the log the list is in now.

CREATE TABLE list_moves (
    move_id INTEGER PRIMARY KEY,
    -- The list that moved. It keeps its id.
    list_id TEXT NOT NULL,
    -- The log it left and the log it went to, as the event log names them.
    from_log TEXT NOT NULL,
    to_log TEXT NOT NULL,
    -- The person who moved it.
    moved_by_person_id TEXT NOT NULL,
    -- When it moved, in milliseconds since 1970.
    moved_at INTEGER NOT NULL
);

CREATE INDEX list_moves_from_log ON list_moves (from_log, list_id);
