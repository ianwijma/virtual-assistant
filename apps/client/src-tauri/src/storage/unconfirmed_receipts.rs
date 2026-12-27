//! The receipts sent for notifications the device store wrote, whose
//! confirmation has not come (`unconfirmed_receipts`). They are sent again on
//! each new connection. On a Linux desktop also those of the requests it
//! carried out for the server, such as a reply for a chat program: a request
//! that comes again and has one is not carried out twice.

use heem_core::ports::PortError;
use heem_protocol::notifications::DeliveryId;
use rusqlite::params;

use super::{DeviceStore, port_error};

impl DeviceStore {
    /// Whether this receipt is kept.
    #[cfg(any(target_os = "linux", test))]
    pub fn has_unconfirmed_receipt(&self, delivery_id: &DeliveryId) -> Result<bool, PortError> {
        self.lock()?
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM unconfirmed_receipts WHERE delivery_id = ?1)",
                params![delivery_id.0],
                |row| row.get(0),
            )
            .map_err(port_error)
    }

    /// Keep a receipt until its confirmation comes. Call it only for a
    /// delivery, change or removal the store wrote, or a request that was
    /// carried out.
    pub fn keep_unconfirmed_receipt(&self, delivery_id: &DeliveryId) -> Result<(), PortError> {
        self.lock()?
            .execute(
                "INSERT OR IGNORE INTO unconfirmed_receipts (delivery_id) VALUES (?1)",
                params![delivery_id.0],
            )
            .map_err(port_error)?;
        Ok(())
    }

    /// The server saved these receipts: they are not sent again.
    pub fn forget_confirmed_receipts(&self, delivery_ids: &[DeliveryId]) -> Result<(), PortError> {
        let connection = self.lock()?;
        for delivery_id in delivery_ids {
            connection
                .execute(
                    "DELETE FROM unconfirmed_receipts WHERE delivery_id = ?1",
                    params![delivery_id.0],
                )
                .map_err(port_error)?;
        }
        Ok(())
    }

    /// Every receipt whose confirmation has not come.
    pub fn unconfirmed_receipts(&self) -> Result<Vec<DeliveryId>, PortError> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare("SELECT delivery_id FROM unconfirmed_receipts ORDER BY delivery_id")
            .map_err(port_error)?;
        let rows = statement
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(port_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(port_error)?;
        Ok(rows.into_iter().map(DeliveryId).collect())
    }
}
