import type { Bridge, RoomsListed } from "@heem/bridge";

/**
 * The names of the household's rooms, asked from the server. Any other answer
 * (a refusal, for one) or a failed request gives no rooms.
 */
export async function findRooms(bridge: Bridge): Promise<string[]> {
  try {
    const answer = await bridge.request("rooms.list", {});
    if (answer.type !== "rooms.listed") return [];
    return (answer.body as RoomsListed).rooms.map((room) => room.room_name);
  } catch {
    return [];
  }
}

/** A typed room that equals an existing one, ignoring case and surrounding spaces, becomes that room's exact name. */
export function canonicalRoom(rooms: string[], typed: string): string {
  const wanted = typed.trim().toLowerCase();
  return rooms.find((room) => room.toLowerCase() === wanted) ?? typed.trim();
}

/** The rooms that contain what is typed. */
export function matchRooms(rooms: string[], typed: string): string[] {
  const wanted = typed.trim().toLowerCase();
  return rooms.filter((room) => room.toLowerCase().includes(wanted));
}
