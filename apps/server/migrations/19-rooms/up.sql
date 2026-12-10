-- The household's rooms, and which room a device is in. A device is in at
-- most one room; a later feature may add to a room with a table of its own.

CREATE TABLE rooms (
    -- The room's opaque id, made by the server.
    room_id TEXT PRIMARY KEY,
    -- The name of the room, as typed the first time. Two rooms never share a name.
    room_name TEXT NOT NULL UNIQUE,
    -- When the room was made, in milliseconds since 1970.
    created_at INTEGER NOT NULL
);

-- The room a device is in. A device without a row is in no room.
CREATE TABLE device_rooms (
    device_id TEXT PRIMARY KEY REFERENCES devices (device_id),
    room_id TEXT NOT NULL REFERENCES rooms (room_id)
);

CREATE INDEX device_rooms_by_room ON device_rooms (room_id);

-- The rooms the devices were in until now become rooms of their own.
INSERT INTO rooms (room_id, room_name, created_at)
SELECT lower(hex(randomblob(16))), room, CAST(strftime('%s', 'now') AS INTEGER) * 1000
FROM (SELECT DISTINCT room FROM devices WHERE room IS NOT NULL);

INSERT INTO device_rooms (device_id, room_id)
SELECT d.device_id, r.room_id
FROM devices d JOIN rooms r ON r.room_name = d.room;

ALTER TABLE devices DROP COLUMN room;
