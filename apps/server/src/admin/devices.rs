//! The device messages of the admin panel. An admin sees and changes every
//! device; a member sees and changes their own personal devices, without the
//! removed ones. A device's
//! kind never changes, so there is no message for it.

use std::collections::BTreeSet;

use heem_core::ports::PortError;
use heem_core::ports::permission::Actor;
use heem_protocol::Envelope;
use heem_protocol::admin::{
    AdminRefusedReason, DeviceFound, DeviceInvitesListed, DevicesListed, GetDevice,
    ListDeviceInvites, ListDevices, ListedDevice, ListedInvite, RenameDevice, SetDeviceRoom,
};
use heem_protocol::admin_logs::AdminAccessKind;
use heem_protocol::devices::DeviceDone;
use heem_protocol::ids::{DeviceId, PersonId, Timestamp};

use super::Admin;
use super::permit::{admin_only, admin_or_active_own_device};
use crate::identity::DeviceRecord;

impl Admin {
    fn listed_device(&self, record: &DeviceRecord) -> Result<ListedDevice, PortError> {
        Ok(ListedDevice {
            device: record.id.clone(),
            name: record.name.clone(),
            kind: record.kind,
            form: self.identity.device_form(&record.id)?,
            person: record.person.clone(),
            room_name: record.room_name.clone(),
            registered_at: Timestamp(record.registered_at),
            revoked: record.revoked,
            connected: self.registry.connected_devices().contains(&record.id),
        })
    }

    /// Note an admin's read or change of a device, when it belongs to a person.
    pub(super) fn note_device_access(
        &self,
        actor: &Actor,
        device: &DeviceId,
        kind: AdminAccessKind,
        request_type: &str,
    ) {
        if let Ok(Some(record)) = self.identity.device_record(device)
            && let Some(person) = record.person
        {
            self.access_log.note(actor, &person, kind, request_type);
        }
    }

    pub(super) fn handle_devices(
        &self,
        actor: &Actor,
        envelope: &Envelope,
    ) -> Result<bool, PortError> {
        let re = envelope.id;
        match envelope.kind.as_str() {
            "devices.list" => {
                if self.decode::<ListDevices>(envelope).is_some() {
                    // A member gets only their own personal devices, no
                    // household devices (decision 1535).
                    let shown: Vec<DeviceRecord> = self
                        .identity
                        .list_devices()?
                        .into_iter()
                        .filter(|record| {
                            admin_only(actor)
                                || (record.person.is_some()
                                    && record.person == actor.person
                                    && !record.revoked)
                        })
                        .collect();
                    // One entry per other person whose devices are shown.
                    let owners: BTreeSet<&PersonId> = shown
                        .iter()
                        .filter_map(|record| record.person.as_ref())
                        .collect();
                    for owner in owners {
                        self.access_log
                            .note(actor, owner, AdminAccessKind::Read, "devices.list");
                    }
                    let devices = shown
                        .iter()
                        .map(|record| self.listed_device(record))
                        .collect::<Result<Vec<_>, _>>()?;
                    self.reply(actor, re, &DevicesListed { devices });
                }
            }
            "devices.get" => {
                let Some(message) = self.decode::<GetDevice>(envelope) else {
                    return Ok(true);
                };
                // A member does not see their removed devices; only an admin
                // sees, and restores, a removed device.
                if !admin_or_active_own_device(&self.identity, actor, &message.device)? {
                    self.deny(actor, re, "you may only read your own devices");
                    return Ok(true);
                }
                match self.identity.device_record(&message.device)? {
                    Some(record) => {
                        if let Some(person) = &record.person {
                            self.access_log.note(
                                actor,
                                person,
                                AdminAccessKind::Read,
                                "devices.get",
                            );
                        }
                        let assistants = self
                            .assistants
                            .for_device(&record.id)?
                            .into_iter()
                            .filter(|assistant| super::assistants::may_see(actor, assistant))
                            .map(|assistant| assistant.id)
                            .collect();
                        self.reply(
                            actor,
                            re,
                            &DeviceFound {
                                device: self.listed_device(&record)?,
                                capabilities: record.capabilities,
                                assistants,
                            },
                        );
                    }
                    None => self.refuse(actor, re, AdminRefusedReason::NotFound, None),
                }
            }
            "devices.rename" => {
                let Some(message) = self.decode::<RenameDevice>(envelope) else {
                    return Ok(true);
                };
                if !admin_or_active_own_device(&self.identity, actor, &message.device)? {
                    self.deny(actor, re, "you may only change your own devices");
                    return Ok(true);
                }
                let name = message.name.trim();
                if name.is_empty() {
                    self.refuse(actor, re, AdminRefusedReason::InvalidValue, None);
                } else if self.identity.rename_device(&message.device, name)? {
                    self.note_device_access(
                        actor,
                        &message.device,
                        AdminAccessKind::Change,
                        "devices.rename",
                    );
                    self.reply(actor, re, &DeviceDone {});
                } else {
                    self.refuse(actor, re, AdminRefusedReason::NotFound, None);
                }
            }
            "devices.set_room" => {
                let Some(message) = self.decode::<SetDeviceRoom>(envelope) else {
                    return Ok(true);
                };
                if !admin_or_active_own_device(&self.identity, actor, &message.device)? {
                    self.deny(actor, re, "you may only change your own devices");
                    return Ok(true);
                }
                let room_name = message.room_name.as_deref().map(str::trim);
                if room_name == Some("") {
                    self.refuse(actor, re, AdminRefusedReason::InvalidValue, None);
                } else if self.identity.set_device_room(&message.device, room_name)? {
                    self.note_device_access(
                        actor,
                        &message.device,
                        AdminAccessKind::Change,
                        "devices.set_room",
                    );
                    self.reply(actor, re, &DeviceDone {});
                } else {
                    self.refuse(actor, re, AdminRefusedReason::NotFound, None);
                }
            }
            "devices.invite_list" => {
                if !admin_only(actor) {
                    self.deny(actor, re, "only an admin may list device invites");
                    return Ok(true);
                }
                if self.decode::<ListDeviceInvites>(envelope).is_some() {
                    let invites = self
                        .device_invites
                        .list()?
                        .into_iter()
                        .map(|invite| ListedInvite {
                            code: invite.code,
                            max_devices: invite.max_devices,
                            devices_added: invite.devices_added,
                            valid_until: invite.valid_until,
                            created_by: invite.created_by,
                        })
                        .collect();
                    self.reply(actor, re, &DeviceInvitesListed { invites });
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use heem_core::ports::permission::Role as CoreRole;
    use heem_protocol::ids::{DeviceId, PersonId};
    use heem_protocol::people::Role;
    use heem_protocol::permission::PermissionDenied;
    use heem_protocol::rooms::{ListRooms, RoomsListed};
    use heem_protocol::session::Capabilities;
    use heem_protocol::signin::{DeviceForm, DeviceKind};

    use super::*;
    use crate::admin::testing::Harness;
    use crate::identity::NewDevice;

    fn device(id: &str, person: &PersonId, name: &str) -> NewDevice {
        NewDevice {
            id: DeviceId(id.into()),
            kind: DeviceKind::Personal,
            person: Some(person.clone()),
            name: name.into(),
            room: None,
            capabilities: Capabilities::default(),
        }
    }

    fn actor(person: &PersonId, role: CoreRole) -> Actor {
        Actor {
            device: DeviceId("d1".into()),
            person: Some(person.clone()),
            role: Some(role),
        }
    }

    #[tokio::test]
    async fn member_sees_only_own_devices_and_cannot_rename_another() {
        let harness = Harness::new();
        let identity = &harness.admin.identity;
        let ann = identity
            .create_first_admin("ann@example.org")
            .unwrap()
            .unwrap();
        let bob = identity
            .invite_person("bob@example.org", Role::Member)
            .unwrap();
        identity
            .register_device(device("d1", &bob.id, "bob phone"))
            .unwrap();
        identity
            .register_device(device("d2", &ann.id, "ann laptop"))
            .unwrap();
        let member = actor(&bob.id, CoreRole::Member);
        let admin = actor(&ann.id, CoreRole::Admin);

        harness.send(&member, ListDevices {}).await;
        let listed: DevicesListed = harness.next().decode().unwrap().unwrap();
        assert_eq!(listed.devices.len(), 1);
        assert_eq!(listed.devices[0].device, DeviceId("d1".into()));
        assert!(listed.devices[0].connected);
        // It never said what it is.
        assert_eq!(listed.devices[0].form, None);

        identity
            .set_device_form(&DeviceId("d1".into()), DeviceForm::Phone)
            .unwrap();
        harness.send(&admin, ListDevices {}).await;
        let listed: DevicesListed = harness.next().decode().unwrap().unwrap();
        assert_eq!(listed.devices.len(), 2);
        assert_eq!(listed.devices[0].form, Some(DeviceForm::Phone));

        let rename = |device: &str| RenameDevice {
            device: DeviceId(device.into()),
            name: "new name".into(),
        };
        harness.send(&member, rename("d2")).await;
        let _: PermissionDenied = harness.next().decode().unwrap().unwrap();
        harness
            .send(
                &member,
                GetDevice {
                    device: DeviceId("d2".into()),
                },
            )
            .await;
        let _: PermissionDenied = harness.next().decode().unwrap().unwrap();
        harness.send(&member, rename("d1")).await;
        let _: DeviceDone = harness.next().decode().unwrap().unwrap();
        harness.send(&admin, rename("d2")).await;
        let _: DeviceDone = harness.next().decode().unwrap().unwrap();
        assert_eq!(
            identity
                .device_record(&DeviceId("d1".into()))
                .unwrap()
                .unwrap()
                .name,
            "new name"
        );
    }

    #[tokio::test]
    async fn a_member_opening_a_device_gets_only_their_own_assistants() {
        let harness = Harness::new();
        let identity = &harness.admin.identity;
        let ann = identity
            .create_first_admin("ann@example.org")
            .unwrap()
            .unwrap();
        let bob = identity
            .invite_person("bob@example.org", Role::Member)
            .unwrap();
        identity
            .register_device(device("d1", &bob.id, "bob phone"))
            .unwrap();
        let mut household = crate::assistants::NewAssistant::default_household("H", "p", "m");
        household.devices = crate::assistants::AssistantDevices::Every;
        harness.admin.assistants.create(household).unwrap();
        let mut own = crate::assistants::NewAssistant::default_household("Own", "p", "m");
        own.owner = Some(bob.id.clone());
        own.serves_guests = false;
        let own = harness.admin.assistants.create(own).unwrap();
        let get = GetDevice {
            device: DeviceId("d1".into()),
        };
        harness
            .send(&actor(&bob.id, CoreRole::Member), get.clone())
            .await;
        let found: DeviceFound = harness.next().decode().unwrap().unwrap();
        assert_eq!(found.assistants, vec![own.id.clone()]);
        harness.send(&actor(&ann.id, CoreRole::Admin), get).await;
        let found: DeviceFound = harness.next().decode().unwrap().unwrap();
        assert_eq!(found.assistants.len(), 2);
    }

    #[tokio::test]
    async fn set_room_makes_a_room_and_clears_it() {
        let harness = Harness::new();
        let identity = &harness.admin.identity;
        let ann = identity
            .create_first_admin("ann@example.org")
            .unwrap()
            .unwrap();
        identity
            .register_device(device("d1", &ann.id, "phone"))
            .unwrap();
        let admin = actor(&ann.id, CoreRole::Admin);
        let set = |room_name: Option<&str>| SetDeviceRoom {
            device: DeviceId("d1".into()),
            room_name: room_name.map(str::to_string),
        };

        harness.send(&admin, set(Some("Kitchen"))).await;
        let _: DeviceDone = harness.next().decode().unwrap().unwrap();
        harness.send(&admin, ListRooms {}).await;
        let rooms: RoomsListed = harness.next().decode().unwrap().unwrap();
        assert_eq!(rooms.rooms.len(), 1);
        assert_eq!(rooms.rooms[0].room_name, "Kitchen");
        harness
            .send(
                &admin,
                GetDevice {
                    device: DeviceId("d1".into()),
                },
            )
            .await;
        let found: DeviceFound = harness.next().decode().unwrap().unwrap();
        assert_eq!(found.device.room_name.as_deref(), Some("Kitchen"));

        // The same name is the same room; none clears the device's room.
        harness.send(&admin, set(Some("Kitchen"))).await;
        let _: DeviceDone = harness.next().decode().unwrap().unwrap();
        harness.send(&admin, set(None)).await;
        let _: DeviceDone = harness.next().decode().unwrap().unwrap();
        harness.send(&admin, ListRooms {}).await;
        let rooms: RoomsListed = harness.next().decode().unwrap().unwrap();
        assert_eq!(rooms.rooms.len(), 1);
        let record = identity
            .device_record(&DeviceId("d1".into()))
            .unwrap()
            .unwrap();
        assert_eq!(record.room_name, None);
    }
}
