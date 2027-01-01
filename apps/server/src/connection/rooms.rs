//! The rooms list for a device that is not signed in yet. It offers the rooms
//! as suggestions when the device is given a room.

use heem_core::ports::PortError;
use heem_protocol::rooms::{ListedRoom, RoomId, RoomsListed};

use crate::identity::Identity;

/// The rooms of the household, as the `rooms.listed` reply.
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
