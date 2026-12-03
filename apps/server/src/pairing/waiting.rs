//! Household devices that wait for an admin's approval.

use std::collections::HashMap;
use std::sync::Mutex;

use heem_protocol::MessageId;
use heem_protocol::devices::WaitingDevice;
use heem_protocol::ids::DeviceId;
use heem_protocol::session::Capabilities;
use tokio::sync::mpsc::UnboundedSender;

use crate::connection::Command;

/// A request to join, kept as long as its connection lasts.
#[derive(Clone)]
pub struct WaitingRequest {
    /// The id the device gets when it is approved.
    pub device: DeviceId,
    /// The name of the device.
    pub name: String,
    /// The room the device is in.
    pub room: Option<String>,
    /// What the device can do.
    pub capabilities: Capabilities,
    /// The invite code the device used, if any.
    pub invite: Option<String>,
    /// The id of the device's `signin.register`, which the grant answers.
    pub register_message: MessageId,
    /// The way to send to the device's connection.
    pub connection: UnboundedSender<Command>,
}

/// The requests that wait for approval. They live in memory only.
#[derive(Default)]
pub struct WaitingDevices {
    requests: Mutex<HashMap<DeviceId, WaitingRequest>>,
}

impl WaitingDevices {
    /// No requests.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a request.
    pub fn add(&self, request: WaitingRequest) {
        self.requests
            .lock()
            .unwrap()
            .insert(request.device.clone(), request);
    }

    /// A copy of a request, when it is waiting. It stays in the list.
    pub fn get(&self, device: &DeviceId) -> Option<WaitingRequest> {
        self.requests.lock().unwrap().get(device).cloned()
    }

    /// Take a request out, when it is waiting.
    pub fn remove(&self, device: &DeviceId) -> Option<WaitingRequest> {
        self.requests.lock().unwrap().remove(device)
    }

    /// The waiting devices, as the list message shows them.
    pub fn list(&self) -> Vec<WaitingDevice> {
        let mut devices: Vec<_> = self
            .requests
            .lock()
            .unwrap()
            .values()
            .map(|request| WaitingDevice {
                device: request.device.clone(),
                name: request.name.clone(),
                room: request.room.clone(),
                capabilities: request.capabilities.clone(),
            })
            .collect();
        devices.sort_by(|a, b| a.device.cmp(&b.device));
        devices
    }
}
