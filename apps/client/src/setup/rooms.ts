/**
 * FAKE until the protocol has a message that lists the rooms of the
 * household: the rooms that already have a device.
 */
export async function findRooms(): Promise<string[]> {
  await new Promise((resolve) => setTimeout(resolve, 100));
  return ["Living room", "Kitchen", "Study"];
}

/** The rooms that contain what is typed. */
export function matchRooms(rooms: string[], typed: string): string[] {
  const wanted = typed.trim().toLowerCase();
  return rooms.filter((room) => room.toLowerCase().includes(wanted));
}
