-- The receipts this device sent for a delivery, change or removal of a
-- notification that `delivered_notifications` took in, whose confirmation
-- (`notifications.confirmed`) has not come. One row per receipt. They go again
-- on each new connection, so a confirmation lost with a connection comes
-- again. One the list could not write never gets a row: it stays unconfirmed
-- and the server sends it again. A row goes when the confirmation comes.
-- Emptied with the other synced state at sign-out or another server.

CREATE TABLE unconfirmed_receipts (
    -- The delivery id the receipt is for.
    delivery_id TEXT PRIMARY KEY NOT NULL
) WITHOUT ROWID;
