//! The rooms message of the admin panel. Any signed-in device may read the
//! rooms: they are the suggestions when a device is given a room.

use heem_core::ports::PortError;
use heem_core::ports::permission::Actor;
use heem_protocol::Envelope;
use heem_protocol::admin::{ListRooms, ListedRoom, RoomId, RoomsListed};

use super::Admin;

impl Admin {
    pub(super) fn handle_rooms(
        &self,
        actor: &Actor,
        envelope: &Envelope,
    ) -> Result<bool, PortError> {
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
            self.reply(actor, envelope.id, &RoomsListed { rooms });
        }
        Ok(true)
    }
}
