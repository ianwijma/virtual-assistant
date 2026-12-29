//! How the requests of the server to applications on this computer ended
//! (`ended_source_requests`), until the server has it.

use heem_core::ports::PortError;
use heem_protocol::notifications::{DeliveryId, SourceActionEnded, SourceActionOutcome};
use rusqlite::params;
use serde_json::Value;

use super::{DeviceStore, json_error, port_error};

impl DeviceStore {
    /// Keep how a request ended. The first end stands.
    pub fn keep_ended_source_request(&self, ended: &SourceActionEnded) -> Result<(), PortError> {
        let outcome = serde_json::to_value(ended.outcome).map_err(json_error)?;
        self.lock()?
            .execute(
                "INSERT OR IGNORE INTO ended_source_requests (delivery_id, request_outcome) \
                 VALUES (?1, ?2)",
                params![ended.delivery_id.0, outcome.as_str()],
            )
            .map_err(port_error)?;
        Ok(())
    }

    /// Every request that ended and that the server has not confirmed.
    pub fn ended_source_requests(&self) -> Result<Vec<SourceActionEnded>, PortError> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare("SELECT delivery_id, request_outcome FROM ended_source_requests")
            .map_err(port_error)?;
        let rows = statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .map_err(port_error)?
            .collect::<Result<Vec<(String, String)>, _>>()
            .map_err(port_error)?;
        rows.into_iter()
            .map(|(delivery_id, outcome)| {
                let outcome: SourceActionOutcome =
                    serde_json::from_value(Value::String(outcome)).map_err(json_error)?;
                Ok(SourceActionEnded {
                    delivery_id: DeliveryId(delivery_id),
                    outcome,
                })
            })
            .collect()
    }

    /// The server has these: they are not told again.
    pub fn forget_ended_source_requests(
        &self,
        delivery_ids: &[DeliveryId],
    ) -> Result<(), PortError> {
        let connection = self.lock()?;
        for delivery_id in delivery_ids {
            connection
                .execute(
                    "DELETE FROM ended_source_requests WHERE delivery_id = ?1",
                    params![delivery_id.0],
                )
                .map_err(port_error)?;
        }
        Ok(())
    }
}
