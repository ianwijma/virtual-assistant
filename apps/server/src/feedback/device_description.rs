//! What goes with a report that a person made by talking to an assistant: the
//! server asks the app on that device for its version, platform and log lines.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use heem_core::ports::permission::Actor;
use heem_protocol::feedback::{DescribeReportDevice, ReportDeviceDescribed};
use heem_protocol::ids::DeviceId;
use heem_protocol::signin::DeviceForm;
use heem_protocol::{Envelope, MessageId};
use tokio::sync::oneshot;

use super::server_log_lines::recent_server_log_lines;
use super::service::{
    APP_LOG_LINES_KEPT, DeviceDetails, LOG_LINE_CHARS_MAX, ReportAttachments, cut_chars,
};
use crate::connection::{ConnectionId, Registry};
use crate::identity::Identity;
use crate::identity::secrets::new_id;

/// How long the app has to answer. Without an answer the report is kept without
/// its part.
const ANSWER_WAIT: Duration = Duration::from_secs(3);

/// A question that waits: where it was sent to, and where the answer goes.
struct Waiter {
    device: DeviceId,
    connection: ConnectionId,
    sender: oneshot::Sender<ReportDeviceDescribed>,
}

/// The questions that wait for an answer, by their key. Kept in memory: an
/// answer that comes after a restart has nobody waiting for it.
#[derive(Default)]
pub struct DeviceDescriptions {
    waiting: Mutex<HashMap<String, Waiter>>,
}

/// Takes the question back when the wait ends, also when it is dropped.
struct Asked<'a> {
    descriptions: &'a DeviceDescriptions,
    description_key: String,
}

impl Drop for Asked<'_> {
    fn drop(&mut self) {
        let mut waiting = self.descriptions.waiting.lock().unwrap();
        waiting.remove(&self.description_key);
    }
}

impl DeviceDescriptions {
    /// Ask the newest connection of the device. `None` when it has none, or
    /// gives no answer in time.
    async fn ask(&self, registry: &Registry, device: &DeviceId) -> Option<ReportDeviceDescribed> {
        let asked = Asked {
            descriptions: self,
            description_key: new_id(),
        };
        let (sender, receiver) = oneshot::channel();
        let question = Envelope::new(
            MessageId(0),
            &DescribeReportDevice {
                description_key: asked.description_key.clone(),
            },
        )
        .ok()?;
        registry.send_to_current_connection(device, |connection| {
            self.waiting.lock().unwrap().insert(
                asked.description_key.clone(),
                Waiter {
                    device: device.clone(),
                    connection,
                    sender,
                },
            );
            Some(question)
        })?;
        tokio::time::timeout(ANSWER_WAIT, receiver).await.ok()?.ok()
    }

    /// An answer came in on `connection`, which is the device `from`. One from
    /// any other device or connection than was asked is ignored. Of a longer
    /// answer than an app gives, only what a report can hold goes on.
    pub fn resolve(
        &self,
        from: &DeviceId,
        connection: ConnectionId,
        mut described: ReportDeviceDescribed,
    ) {
        let lines = &mut described.app_log_lines;
        lines.drain(..lines.len().saturating_sub(APP_LOG_LINES_KEPT));
        for line in lines {
            *line = cut_chars(line, LOG_LINE_CHARS_MAX);
        }
        let mut waiting = self.waiting.lock().unwrap();
        if waiting
            .get(&described.description_key)
            .is_some_and(|waiter| waiter.device == *from && waiter.connection == connection)
            && let Some(waiter) = waiting.remove(&described.description_key)
        {
            let _ = waiter.sender.send(described);
        }
    }
}

/// The attachments of a real report: from the device over its connection, and
/// the server's own log lines.
pub struct LiveReportAttachments {
    connections: Arc<Registry>,
    identity: Identity,
}

impl LiveReportAttachments {
    /// The attachments over the live connections.
    pub fn new(connections: Arc<Registry>, identity: Identity) -> Self {
        Self {
            connections,
            identity,
        }
    }
}

#[async_trait::async_trait]
impl ReportAttachments for LiveReportAttachments {
    async fn device_details(&self, actor: &Actor) -> DeviceDetails {
        let form = self.identity.device_form(&actor.device).ok().flatten();
        let described = self
            .connections
            .report_devices
            .ask(&self.connections, &actor.device)
            .await;
        let device_type = form.map(|form| {
            match form {
                DeviceForm::Phone => "Phone",
                DeviceForm::Tablet => "Tablet",
                DeviceForm::Desktop => "Desktop",
                DeviceForm::WebApp => "Web app",
                DeviceForm::AdminPanel => "Admin panel",
            }
            .to_string()
        });
        match described {
            Some(described) => DeviceDetails {
                app_version: Some(described.app_version),
                platform: Some(described.platform),
                device_type,
                app_log_lines: described.app_log_lines,
            },
            None => DeviceDetails {
                device_type,
                ..DeviceDetails::default()
            },
        }
    }

    fn server_log_lines(&self) -> Vec<String> {
        recent_server_log_lines()
    }
}

#[cfg(test)]
mod tests {
    use tokio::sync::mpsc::unbounded_channel;

    use super::*;
    use crate::connection::Command;

    #[tokio::test]
    async fn only_the_connection_that_was_asked_answers() {
        let registry = Registry::new();
        let device = DeviceId("desktop".into());
        let (sender, mut sent) = unbounded_channel();
        let connection = registry.register(sender);
        registry.set_device(connection, device.clone());

        let answer = async {
            let Some(Command::Send(question)) = sent.recv().await else {
                panic!("nothing was asked");
            };
            let question: DescribeReportDevice = question.decode().unwrap().unwrap();
            let described = |app_version: &str| ReportDeviceDescribed {
                description_key: question.description_key.clone(),
                app_version: app_version.to_string(),
                platform: "linux".to_string(),
                app_log_lines: vec!["x".repeat(LOG_LINE_CHARS_MAX + 1); APP_LOG_LINES_KEPT + 1],
            };
            let descriptions = &registry.report_devices;
            let other = DeviceId("tablet".into());
            descriptions.resolve(&other, connection, described("wrong device"));
            descriptions.resolve(&device, connection + 1, described("wrong connection"));
            descriptions.resolve(&device, connection, described("1.2.3"));
        };
        let (described, ()) = tokio::join!(registry.report_devices.ask(&registry, &device), answer);
        let described = described.unwrap();
        assert_eq!(described.app_version, "1.2.3");
        assert_eq!(described.app_log_lines.len(), APP_LOG_LINES_KEPT);
        assert_eq!(described.app_log_lines[0].len(), LOG_LINE_CHARS_MAX);
        assert!(registry.report_devices.waiting.lock().unwrap().is_empty());

        let away = DeviceId("phone".into());
        assert!(
            registry
                .report_devices
                .ask(&registry, &away)
                .await
                .is_none()
        );
    }
}
