-- Where a stored request timeline came from: the device, and the person when
-- one was recognised. Both are null for a timeline kept without an origin.

ALTER TABLE request_timelines ADD COLUMN device_id TEXT;
ALTER TABLE request_timelines ADD COLUMN person_id TEXT;

CREATE INDEX request_timelines_device ON request_timelines (device_id, finished_at);
CREATE INDEX request_timelines_person ON request_timelines (person_id, finished_at);
