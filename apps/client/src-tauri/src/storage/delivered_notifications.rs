//! The notifications delivered to the device (`delivered_notifications`),
//! filled from the server's `notifications.delivered|changed|removed` messages
//! and read by the notifications read.

use heem_core::ports::PortError;
use heem_protocol::notifications::{Notification, NotificationId};
use rusqlite::params;

use super::{DeviceStore, json_error, port_error};

impl DeviceStore {
    /// Keep a delivered or changed notification, replacing the one held. Only
    /// while a sign-in is kept: the check and the write are one statement under
    /// one lock, so a sign-out cannot fall between them. Without a sign-in
    /// nothing is written. Returns whether it was written.
    pub fn keep_delivered_notification(
        &self,
        notification: &Notification,
    ) -> Result<bool, PortError> {
        let notification_json = serde_json::to_string(notification).map_err(json_error)?;
        let written = self
            .lock()?
            .execute(
                "INSERT INTO delivered_notifications \
                 (notification_id, arrived_at_ms, notification_json) \
                 SELECT ?1, ?2, ?3 WHERE EXISTS (SELECT 1 FROM kept_sign_in WHERE id = 1) \
                 ON CONFLICT(notification_id) DO UPDATE SET \
                 arrived_at_ms = excluded.arrived_at_ms, \
                 notification_json = excluded.notification_json",
                params![
                    notification.notification_id.0,
                    notification.arrived_at.0,
                    notification_json
                ],
            )
            .map_err(port_error)?;
        Ok(written > 0)
    }

    /// Drop a notification the server removed.
    pub fn remove_delivered_notification(
        &self,
        notification_id: &NotificationId,
    ) -> Result<(), PortError> {
        self.lock()?
            .execute(
                "DELETE FROM delivered_notifications WHERE notification_id = ?1",
                params![notification_id.0],
            )
            .map_err(port_error)?;
        Ok(())
    }

    /// Every notification held, the oldest arrival first.
    pub fn delivered_notifications(&self) -> Result<Vec<Notification>, PortError> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT notification_json FROM delivered_notifications \
                 ORDER BY arrived_at_ms, notification_id",
            )
            .map_err(port_error)?;
        let rows = statement
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(port_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(port_error)?;
        rows.into_iter()
            .map(|json| serde_json::from_str(&json).map_err(json_error))
            .collect()
    }
}
