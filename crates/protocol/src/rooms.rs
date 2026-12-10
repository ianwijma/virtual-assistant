//! The rooms list: `rooms.list` and `rooms.listed`.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;

/// A room's id. An opaque string.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
pub struct RoomId(pub String);

/// One room.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ListedRoom {
    /// The id of the room.
    pub room: RoomId,
    /// The name of the room.
    pub room_name: String,
}

/// Device to server: the rooms.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct ListRooms {}

impl Message for ListRooms {
    const TYPE: &'static str = "rooms.list";
}

/// Server to device: the rooms. Answers `rooms.list`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct RoomsListed {
    /// The rooms.
    pub rooms: Vec<ListedRoom>,
}

impl Message for RoomsListed {
    const TYPE: &'static str = "rooms.listed";
}
