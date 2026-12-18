//! Sending a command to one device: the server asks the device to do
//! something on itself, such as opening its settings. The device answers with
//! an outcome, which reaches whoever is waiting for it.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use heem_protocol::device_control::{
    DeviceCommand, DeviceCommandKind, DeviceCommandOutcome, DeviceCommandResult,
};
use heem_protocol::ids::{CommandKey, DeviceId};
use heem_protocol::{Envelope, MessageIds};
use tokio::sync::oneshot;

use super::Registry;

/// How long a caller waits for the device's outcome.
pub const OUTCOME_TIMEOUT: Duration = Duration::from_secs(5);

type Waiting = Mutex<HashMap<CommandKey, (DeviceId, oneshot::Sender<DeviceCommandResult>)>>;

#[derive(Default)]
struct WaitersInner {
    next_key: AtomicU64,
    waiting: Waiting,
}

/// The commands that wait for an outcome, by command key. Cloning shares them.
#[derive(Clone, Default)]
pub struct DeviceCommandWaiters {
    inner: Arc<WaitersInner>,
}

impl DeviceCommandWaiters {
    /// Start waiting for the outcome of a command sent to this device.
    fn expect(&self, device: &DeviceId) -> (CommandKey, oneshot::Receiver<DeviceCommandResult>) {
        let key = CommandKey(
            self.inner
                .next_key
                .fetch_add(1, Ordering::Relaxed)
                .to_string(),
        );
        let (sender, receiver) = oneshot::channel();
        self.inner
            .waiting
            .lock()
            .unwrap()
            .insert(key.clone(), (device.clone(), sender));
        (key, receiver)
    }

    fn forget(&self, key: &CommandKey) {
        self.inner.waiting.lock().unwrap().remove(key);
    }

    /// An outcome arrived from `from`. It reaches the waiter only when the
    /// command went to that same device; an outcome from any other device is
    /// ignored.
    pub fn resolve(&self, from: &DeviceId, outcome: DeviceCommandOutcome) {
        let mut waiting = self.inner.waiting.lock().unwrap();
        if waiting
            .get(&outcome.command_key)
            .is_some_and(|(addressed, _)| addressed == from)
            && let Some((_, sender)) = waiting.remove(&outcome.command_key)
        {
            let _ = sender.send(outcome.outcome);
        }
    }
}

/// A command that was sent and whose outcome may still come.
pub struct PendingOutcome {
    key: CommandKey,
    receiver: oneshot::Receiver<DeviceCommandResult>,
    waiters: DeviceCommandWaiters,
}

impl PendingOutcome {
    /// Wait for the device's outcome. `None` when none came in time.
    pub async fn wait(self, timeout: Duration) -> Option<DeviceCommandResult> {
        let answer = tokio::time::timeout(timeout, self.receiver).await;
        self.waiters.forget(&self.key);
        answer.ok().and_then(Result::ok)
    }
}

/// Send a command to the current (newest) connection of the one device. When
/// the envelope was queued to that connection it returns the pending outcome;
/// otherwise `None`. No other device and no older connection of the device
/// receives anything.
pub fn send_device_command(
    registry: &Registry,
    ids: &mut MessageIds,
    device: &DeviceId,
    command: DeviceCommandKind,
) -> Option<PendingOutcome> {
    let connection = registry.current_connection(device)?;
    let waiters = registry.device_commands.clone();
    let (command_key, receiver) = waiters.expect(device);
    let sent = Envelope::new(
        ids.next(),
        &DeviceCommand {
            command_key: command_key.clone(),
            command,
        },
    )
    .is_ok_and(|envelope| registry.send_to_connection(connection, envelope));
    if !sent {
        waiters.forget(&command_key);
        return None;
    }
    Some(PendingOutcome {
        key: command_key,
        receiver,
        waiters,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connection::Command;
    use tokio::sync::mpsc::unbounded_channel;

    #[test]
    fn only_the_newest_connection_of_a_device_gets_the_command() {
        let registry = Registry::new();
        let mut ids = MessageIds::new();
        let device = DeviceId("desktop".into());
        let (old_sender, mut old_receiver) = unbounded_channel();
        let (new_sender, mut new_receiver) = unbounded_channel();
        let old = registry.register(old_sender);
        registry.set_device(old, device.clone());
        let new = registry.register(new_sender);
        registry.set_device(new, device.clone());
        assert!(
            send_device_command(
                &registry,
                &mut ids,
                &device,
                DeviceCommandKind::OpenSettings
            )
            .is_some()
        );
        assert!(matches!(new_receiver.try_recv(), Ok(Command::Send(_))));
        assert!(old_receiver.try_recv().is_err());
    }

    #[test]
    fn a_device_without_a_connection_gets_nothing() {
        let registry = Registry::new();
        let mut ids = MessageIds::new();
        let device = DeviceId("tablet".into());
        assert!(
            send_device_command(
                &registry,
                &mut ids,
                &device,
                DeviceCommandKind::OpenSettings
            )
            .is_none()
        );
    }

    fn connect(registry: &Registry, name: &str) -> DeviceId {
        let device = DeviceId(name.into());
        let (sender, receiver) = unbounded_channel();
        // The receiver stays open for the test's length.
        std::mem::forget(receiver);
        let connection = registry.register(sender);
        registry.set_device(connection, device.clone());
        device
    }

    fn outcome_for(key: &CommandKey) -> DeviceCommandOutcome {
        DeviceCommandOutcome {
            command_key: key.clone(),
            outcome: DeviceCommandResult::Done,
        }
    }

    #[tokio::test]
    async fn a_reply_from_the_addressed_device_resolves_the_wait() {
        let registry = Registry::new();
        let mut ids = MessageIds::new();
        let desktop = connect(&registry, "desktop");
        let pending = send_device_command(
            &registry,
            &mut ids,
            &desktop,
            DeviceCommandKind::OpenSettings,
        )
        .unwrap();
        registry
            .device_commands
            .resolve(&desktop, outcome_for(&pending.key));
        assert_eq!(
            pending.wait(OUTCOME_TIMEOUT).await,
            Some(DeviceCommandResult::Done)
        );
    }

    #[tokio::test]
    async fn a_reply_from_another_device_does_not_resolve_the_wait() {
        let registry = Registry::new();
        let mut ids = MessageIds::new();
        let desktop = connect(&registry, "desktop");
        let tablet = connect(&registry, "tablet");
        let pending = send_device_command(
            &registry,
            &mut ids,
            &desktop,
            DeviceCommandKind::OpenSettings,
        )
        .unwrap();
        registry
            .device_commands
            .resolve(&tablet, outcome_for(&pending.key));
        let key = pending.key.clone();
        assert_eq!(pending.wait(Duration::from_millis(50)).await, None);
        // The wait is cleaned up after the timeout.
        assert!(
            registry
                .device_commands
                .inner
                .waiting
                .lock()
                .unwrap()
                .get(&key)
                .is_none()
        );
    }
}
