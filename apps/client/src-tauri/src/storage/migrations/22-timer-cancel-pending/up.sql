-- The id of the `timer.cancelled` change a person made on this device that the
-- server has not settled yet. The row stays, hidden from the page and from
-- ringing, with the server's state folded into it. When the server refuses the
-- cancel, the row comes back. When it accepts, the echo of the cancel removes it.
ALTER TABLE timers ADD COLUMN cancel_pending_change_id TEXT;
