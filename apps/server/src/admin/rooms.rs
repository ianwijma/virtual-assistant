//! The rooms messages of the admin panel. Any signed-in device may read the
//! rooms: they are the suggestions when a device is given a room. Only an
//! admin renames or removes one.

use heem_core::ports::PortError;
use heem_core::ports::permission::Actor;
use heem_protocol::Envelope;
use heem_protocol::admin::{AdminRefusedReason, RemoveRoom, RenameRoom};
use heem_protocol::devices::DeviceDone;
use heem_protocol::rooms::{ListRooms, ListedRoom, RoomId, RoomsListed};

use super::Admin;
use super::permit::admin_only;
use crate::identity::{RoomChange, RoomRemoval};

impl Admin {
    pub(super) fn handle_rooms(
        &self,
        actor: &Actor,
        envelope: &Envelope,
    ) -> Result<bool, PortError> {
        let re = envelope.id;
        match envelope.kind.as_str() {
            "rooms.list" => {
                if self.decode::<ListRooms>(envelope).is_some() {
                    let rooms = self
                        .identity
                        .list_rooms()?
                        .into_iter()
                        .map(|(room, room_name)| ListedRoom {
                            room: RoomId(room),
                            room_name,
                        })
                        .collect();
                    self.reply(actor, re, &RoomsListed { rooms });
                }
            }
            "rooms.rename" => {
                if !admin_only(actor) {
                    self.deny(actor, re, "only an admin may rename a room");
                    return Ok(true);
                }
                let Some(message) = self.decode::<RenameRoom>(envelope) else {
                    return Ok(true);
                };
                let room_name = message.room_name.trim();
                if room_name.is_empty() {
                    self.refuse(actor, re, AdminRefusedReason::InvalidValue, None);
                    return Ok(true);
                }
                match self.identity.rename_room(&message.room.0, room_name)? {
                    RoomChange::Done => self.reply(actor, re, &DeviceDone {}),
                    RoomChange::NotFound => {
                        self.refuse(actor, re, AdminRefusedReason::NotFound, None)
                    }
                    RoomChange::NameTaken => {
                        self.refuse(actor, re, AdminRefusedReason::InvalidValue, None)
                    }
                }
            }
            "rooms.remove" => {
                if !admin_only(actor) {
                    self.deny(actor, re, "only an admin may remove a room");
                    return Ok(true);
                }
                let Some(message) = self.decode::<RemoveRoom>(envelope) else {
                    return Ok(true);
                };
                match self.identity.remove_room(&message.room.0)? {
                    RoomRemoval::Done => self.reply(actor, re, &DeviceDone {}),
                    RoomRemoval::NotFound => {
                        self.refuse(actor, re, AdminRefusedReason::NotFound, None)
                    }
                    RoomRemoval::InUse => {
                        self.refuse(actor, re, AdminRefusedReason::InvalidValue, None)
                    }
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
    use heem_protocol::admin::{AdminRefused, SetDeviceRoom};
    use heem_protocol::ids::{DeviceId, PersonId};
    use heem_protocol::permission::PermissionDenied;
    use heem_protocol::session::Capabilities;
    use heem_protocol::signin::DeviceKind;

    use super::*;
    use crate::admin::testing::Harness;
    use crate::identity::NewDevice;

    fn actor(person: &PersonId, role: CoreRole) -> Actor {
        Actor {
            device: DeviceId("d1".into()),
            person: Some(person.clone()),
            role: Some(role),
        }
    }

    #[tokio::test]
    async fn admin_renames_and_removes_a_room_and_a_member_may_not() {
        let harness = Harness::new();
        let identity = &harness.admin.identity;
        let ann = identity
            .create_first_admin("ann@example.org")
            .unwrap()
            .unwrap();
        identity
            .register_device(NewDevice {
                id: DeviceId("d1".into()),
                kind: DeviceKind::Personal,
                person: Some(ann.id.clone()),
                name: "phone".into(),
                room: None,
                capabilities: Capabilities::default(),
            })
            .unwrap();
        let admin = actor(&ann.id, CoreRole::Admin);
        let member = actor(&ann.id, CoreRole::Member);

        for name in ["Kitchen", "Hall"] {
            harness
                .send(
                    &admin,
                    SetDeviceRoom {
                        device: DeviceId("d1".into()),
                        room_name: Some(name.into()),
                    },
                )
                .await;
            let _: DeviceDone = harness.next().decode().unwrap().unwrap();
        }
        harness.send(&admin, ListRooms {}).await;
        let listed: RoomsListed = harness.next().decode().unwrap().unwrap();
        let id_of = |name: &str| {
            listed
                .rooms
                .iter()
                .find(|room| room.room_name == name)
                .unwrap()
                .room
                .clone()
        };
        let (kitchen, hall) = (id_of("Kitchen"), id_of("Hall"));
        // The device is in the last room it was put in.
        assert_eq!(
            identity
                .device_record(&DeviceId("d1".into()))
                .unwrap()
                .unwrap()
                .room_name
                .as_deref(),
            Some("Hall")
        );

        // A member may do neither.
        harness
            .send(
                &member,
                RenameRoom {
                    room: kitchen.clone(),
                    room_name: "Den".into(),
                },
            )
            .await;
        let _: PermissionDenied = harness.next().decode().unwrap().unwrap();
        harness
            .send(&member, RemoveRoom { room: hall.clone() })
            .await;
        let _: PermissionDenied = harness.next().decode().unwrap().unwrap();

        // The name of another room is refused; a free one is taken.
        harness
            .send(
                &admin,
                RenameRoom {
                    room: kitchen.clone(),
                    room_name: "Hall".into(),
                },
            )
            .await;
        let refused: AdminRefused = harness.next().decode().unwrap().unwrap();
        assert_eq!(refused.reason, AdminRefusedReason::InvalidValue);
        harness
            .send(
                &admin,
                RenameRoom {
                    room: kitchen,
                    room_name: "Den".into(),
                },
            )
            .await;
        let _: DeviceDone = harness.next().decode().unwrap().unwrap();

        // A room with a device in it cannot be removed.
        harness
            .send(&admin, RemoveRoom { room: hall.clone() })
            .await;
        let refused: AdminRefused = harness.next().decode().unwrap().unwrap();
        assert_eq!(refused.reason, AdminRefusedReason::InvalidValue);
        // Once the device's room is cleared, it can.
        assert!(
            identity
                .set_device_room(&DeviceId("d1".into()), None)
                .unwrap()
        );
        harness
            .send(&admin, RemoveRoom { room: hall.clone() })
            .await;
        let _: DeviceDone = harness.next().decode().unwrap().unwrap();
        harness.send(&admin, RemoveRoom { room: hall }).await;
        let _: AdminRefused = harness.next().decode().unwrap().unwrap();
        harness.send(&admin, ListRooms {}).await;
        let listed: RoomsListed = harness.next().decode().unwrap().unwrap();
        let names: Vec<_> = listed.rooms.iter().map(|r| r.room_name.as_str()).collect();
        assert_eq!(names, ["Den"]);
    }
}
