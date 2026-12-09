-- Which Notifications item shows which approval, so an answer on the item finds
-- its approval, also after a restart. One row for each approval that was posted.

CREATE TABLE approval_notifications (
    approval_id TEXT PRIMARY KEY REFERENCES approvals (approval_id) ON DELETE CASCADE,
    notification_id TEXT NOT NULL UNIQUE
);
