-- Which Notifications item shows which approval, so an answer on the item finds
-- its approval, also after a restart. One row for each item that was posted: an
-- approval has one item, except an admin approval, which has one for each admin.

CREATE TABLE approval_notifications (
    approval_id TEXT NOT NULL REFERENCES approvals (approval_id) ON DELETE CASCADE,
    notification_id TEXT NOT NULL UNIQUE,
    PRIMARY KEY (approval_id, notification_id)
);
