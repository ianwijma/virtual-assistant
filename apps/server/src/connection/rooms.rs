//! The rooms list for a device that is not signed in yet. It offers the rooms
//! as suggestions when the device is given a room.

use heem_core::ports::PortError;
use heem_protocol::rooms::{ListedRoom, RoomId, RoomsListed};

use crate::identity::Identity;
use crate::pairing::DeviceInvites;

/// Whether the invite a device entered still works: not expired, withdrawn or
/// used up. Checked at each `rooms.list`, so a withdrawn invite stops the list.
#[allow(dead_code)] // Called from the session in the wiring pull request.
pub(super) fn invite_still_works(invites: &DeviceInvites, code: &str) -> Result<bool, PortError> {
    Ok(invites.check(code)?.is_ok())
}

/// Whether the person of a confirmed code is still a member of the household,
/// as `signin.register` checks. Checked at each `rooms.list`.
#[allow(dead_code)] // Called from the session in the wiring pull request.
pub(super) fn member_still_exists(identity: &Identity, email: &str) -> Result<bool, PortError> {
    Ok(identity
        .person_by_email(email)?
        .is_some_and(|person| !person.removed))
}

/// The rooms of the household, as the `rooms.listed` reply.
#[allow(dead_code)] // Called from the session in the wiring pull request.
pub(super) fn rooms_listed(identity: &Identity) -> Result<RoomsListed, PortError> {
    let rooms = identity
        .list_rooms()?
        .into_iter()
        .map(|(room, room_name)| ListedRoom {
            room: RoomId(room),
            room_name,
        })
        .collect();
    Ok(RoomsListed { rooms })
}
