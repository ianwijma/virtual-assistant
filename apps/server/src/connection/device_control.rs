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
use super::registry::ConnectionId;

/// How long a caller waits for the device's outcome.
pub const OUTCOME_TIMEOUT: Duration = Duration::from_secs(5);

/// A command that waits: the device and the connection it was sent to, and
/// where the outcome goes.
struct Waiter {
    device: DeviceId,
    connection: ConnectionId,
    sender: oneshot::Sender<DeviceCommandResult>,
}

type Waiting = Mutex<HashMap<CommandKey, Waiter>>;

struct WaitersInner {
    /// Random per server start, so a key of an earlier run is never reused.
    key_prefix: String,
    next_key: AtomicU64,
    waiting: Waiting,
}

impl Default for WaitersInner {
    fn default() -> Self {
        let mut random = [0u8; 8];
        getrandom::fill(&mut random).expect("the system has a source of random numbers");
        let key_prefix = random.iter().map(|byte| format!("{byte:02x}")).collect();
        Self {
            key_prefix,
            next_key: AtomicU64::new(0),
            waiting: Waiting::default(),
        }
    }
}

/// The commands that wait for an outcome, by command key. Cloning shares them.
#[derive(Clone, Default)]
pub struct DeviceCommandWaiters {
    inner: Arc<WaitersInner>,
}

impl DeviceCommandWaiters {
    /// Start waiting for the outcome of a command sent to this connection of
    /// this device.
    fn expect(
        &self,
        device: &DeviceId,
        connection: ConnectionId,
    ) -> (CommandKey, oneshot::Receiver<DeviceCommandResult>) {
        let key = CommandKey(format!(
            "{}-{}",
            self.inner.key_prefix,
            self.inner.next_key.fetch_add(1, Ordering::Relaxed)
        ));
        let (sender, receiver) = oneshot::channel();
        self.inner.waiting.lock().unwrap().insert(
            key.clone(),
            Waiter {
                device: device.clone(),
                connection,
                sender,
            },
        );
        (key, receiver)
    }

    fn forget(&self, key: &CommandKey) {
        self.inner.waiting.lock().unwrap().remove(key);
    }

    /// An outcome arrived on `connection`, which is the device `from`. It
    /// reaches the waiter only when the command was sent on that same
    /// connection; an outcome from any other device or connection is ignored.
    pub fn resolve(
        &self,
        from: &DeviceId,
        connection: ConnectionId,
        outcome: DeviceCommandOutcome,
    ) {
        let mut waiting = self.inner.waiting.lock().unwrap();
        if waiting
            .get(&outcome.command_key)
            .is_some_and(|waiter| waiter.device == *from && waiter.connection == connection)
            && let Some(waiter) = waiting.remove(&outcome.command_key)
        {
            let _ = waiter.sender.send(outcome.outcome);
        }
    }
}

/// A command that was sent and whose outcome may still come. Dropping it,
/// for example when the turn that waits is aborted, removes the waiter.
pub struct PendingOutcome {
    key: CommandKey,
    receiver: oneshot::Receiver<DeviceCommandResult>,
    waiters: DeviceCommandWaiters,
}

impl PendingOutcome {
    /// Wait for the device's outcome. `None` when none came in time.
    pub async fn wait(mut self, timeout: Duration) -> Option<DeviceCommandResult> {
        let answer = tokio::time::timeout(timeout, &mut self.receiver).await;
        answer.ok().and_then(Result::ok)
    }
}

impl Drop for PendingOutcome {
    fn drop(&mut self) {
        self.waiters.forget(&self.key);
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
    let waiters = registry.device_commands.clone();
    let mut waiting = None;
    let sent = registry.send_to_current_connection(device, |connection| {
        let (command_key, receiver) = waiters.expect(device, connection);
        let envelope = Envelope::new(
            ids.next(),
            &DeviceCommand {
                command_key: command_key.clone(),
                command,
            },
        )
        .ok();
        waiting = Some((command_key, receiver));
        envelope
    });
    let (command_key, receiver) = waiting?;
    if sent.is_none() {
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

    fn connect_as(registry: &Registry, device: &DeviceId) -> ConnectionId {
        let (sender, receiver) = unbounded_channel();
        // The receiver stays open for the test's length.
        std::mem::forget(receiver);
        let connection = registry.register(sender);
        registry.set_device(connection, device.clone());
        connection
    }

    fn connect(registry: &Registry, name: &str) -> (DeviceId, ConnectionId) {
        let device = DeviceId(name.into());
        let connection = connect_as(registry, &device);
        (device, connection)
    }

    fn waiting_count(registry: &Registry) -> usize {
        registry.device_commands.inner.waiting.lock().unwrap().len()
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
        let (desktop, connection) = connect(&registry, "desktop");
        let pending = send_device_command(
            &registry,
            &mut ids,
            &desktop,
            DeviceCommandKind::OpenSettings,
        )
        .unwrap();
        registry
            .device_commands
            .resolve(&desktop, connection, outcome_for(&pending.key));
        assert_eq!(
            pending.wait(OUTCOME_TIMEOUT).await,
            Some(DeviceCommandResult::Done)
        );
    }

    #[tokio::test]
    async fn a_reply_from_another_device_does_not_resolve_the_wait() {
        let registry = Registry::new();
        let mut ids = MessageIds::new();
        let (desktop, _) = connect(&registry, "desktop");
        let (tablet, tablet_connection) = connect(&registry, "tablet");
        let pending = send_device_command(
            &registry,
            &mut ids,
            &desktop,
            DeviceCommandKind::OpenSettings,
        )
        .unwrap();
        registry
            .device_commands
            .resolve(&tablet, tablet_connection, outcome_for(&pending.key));
        assert_eq!(pending.wait(Duration::from_millis(50)).await, None);
        // The wait is cleaned up after the timeout.
        assert_eq!(waiting_count(&registry), 0);
    }

    #[tokio::test]
    async fn a_reply_from_another_connection_of_the_device_is_ignored() {
        let registry = Registry::new();
        let mut ids = MessageIds::new();
        let (desktop, _) = connect(&registry, "desktop");
        let pending = send_device_command(
            &registry,
            &mut ids,
            &desktop,
            DeviceCommandKind::OpenSettings,
        )
        .unwrap();
        // A newer connection of the same device answers: not the one asked.
        let other = connect_as(&registry, &desktop);
        registry
            .device_commands
            .resolve(&desktop, other, outcome_for(&pending.key));
        assert_eq!(pending.wait(Duration::from_millis(50)).await, None);
    }

    #[tokio::test]
    async fn dropping_the_pending_outcome_removes_the_waiter() {
        let registry = Registry::new();
        let mut ids = MessageIds::new();
        let (desktop, _) = connect(&registry, "desktop");
        let pending = send_device_command(
            &registry,
            &mut ids,
            &desktop,
            DeviceCommandKind::OpenSettings,
        )
        .unwrap();
        assert_eq!(waiting_count(&registry), 1);
        // The turn that waits is aborted mid-wait: its future is dropped.
        let wait = tokio::spawn(pending.wait(OUTCOME_TIMEOUT));
        tokio::task::yield_now().await;
        wait.abort();
        let _ = wait.await;
        assert_eq!(waiting_count(&registry), 0);
    }
}
