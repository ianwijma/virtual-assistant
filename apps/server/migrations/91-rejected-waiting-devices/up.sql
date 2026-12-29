-- A household device that an admin rejects may not hear it at once. Its request stays,
-- marked, so the server tells it that it was not approved when it comes back with its
-- waiting token (decision 2664).
--
-- When an admin rejected the request. Not set on one that waits or was approved.
ALTER TABLE waiting_devices ADD COLUMN rejected_at INTEGER;
