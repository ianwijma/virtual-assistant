//! Send a list to a device: the devices a list can go to, and the notice the other
//! device gets.

use heem_core::notifications::{NotificationSender, SendRequest, SendTarget};
use heem_core::ports::PortError;
use heem_core::ports::lists::ListSummary;
use heem_core::ports::permission::{Actor, Owner};
use heem_protocol::clipboard::ClipboardSendTarget;
use heem_protocol::ids::DeviceId;
use heem_protocol::lists::ListsSendTargets;
use heem_protocol::notifications::{ListRef, NotificationKind};
use heem_protocol::signin::DeviceKind;

use crate::identity::Identity;

/// The devices `list` can be sent to by `actor`: the asking person's other devices, and
/// the household's when the list is not private. The sending device is left out.
pub fn send_targets(
    identity: &Identity,
    actor: &Actor,
    list: &ListSummary,
) -> Result<ListsSendTargets, PortError> {
    let mut devices = Vec::new();
    for record in identity.list_devices()? {
        if record.revoked || record.signed_out || record.id == actor.device {
            continue;
        }
        let own = actor.person.is_some() && record.person == actor.person;
        let household = record.kind == DeviceKind::Household && list.owner == Owner::Household;
        if own || household {
            devices.push(ClipboardSendTarget {
                device_id: record.id,
                device_name: record.name,
            });
        }
    }
    Ok(ListsSendTargets { devices })
}

/// Send `list` to a device the actor may send it to. The device gets a notification that
/// names the list and who sent it, and opens the list.
pub async fn send_list(
    identity: &Identity,
    notifications: &dyn NotificationSender,
    actor: &Actor,
    list: &ListSummary,
    device: &DeviceId,
) -> Result<(), PortError> {
    let targets = send_targets(identity, actor, list)?;
    if !targets.devices.iter().any(|t| &t.device_id == device) {
        return Err(PortError::refused("the list cannot be sent to that device"));
    }
    let from_device = identity
        .device_by_id(&actor.device)?
        .map(|sender| sender.name)
        .unwrap_or_default();
    let from_person = match &actor.person {
        Some(person) => identity.person_name(person)?,
        None => None,
    };
    let body = match from_person {
        Some(person) => format!("Sent by {person} from {from_device}"),
        None => format!("Sent by {from_device}"),
    };
    let request = SendRequest {
        target: SendTarget::Device(device.0.clone()),
        title: list.name.clone(),
        body,
        announcement: false,
        kind: NotificationKind::Notification,
        timer_ring: None,
        list_ref: Some(ListRef {
            list_id: list.id.clone(),
        }),
        sent_by_assistant: None,
    };
    notifications.send(actor, request).await?;
    Ok(())
}
