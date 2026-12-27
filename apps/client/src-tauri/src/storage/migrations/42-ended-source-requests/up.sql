-- How each request of the server to an application on this computer ended, such as a
-- reply for a chat program. One row per request, kept until the server has it, also over
-- a restart: a request that comes again is not done twice, and its end is told again.
-- Emptied with the other synced state at sign-out or another server.

CREATE TABLE ended_source_requests (
    -- The id the server gave the request.
    delivery_id TEXT PRIMARY KEY NOT NULL,
    -- `carried_out`, or why it failed: `notification_gone`, `not_offered`,
    -- `application_gone` or `not_handed_over`.
    request_outcome TEXT NOT NULL
) WITHOUT ROWID;
