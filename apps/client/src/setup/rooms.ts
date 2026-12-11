import type { Bridge, RoomsListed } from "@heem/bridge";

/**
 * The names of the household's rooms, asked from the server. Any other answer
 * (a refusal, for one), a failed request or no answer within 5 seconds gives
 * no rooms, so a room can still be typed.
 */
export async function findRooms(bridge: Bridge): Promise<string[]> {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const giveUp = new Promise<string[]>((resolve) => {
    timer = setTimeout(() => resolve([]), ROOMS_WAIT);
  });
  const ask = (async () => {
    try {
      const answer = await bridge.request("rooms.list", {});
      if (answer.type !== "rooms.listed") return [];
      return (answer.body as RoomsListed).rooms.map((room) => room.room_name);
    } catch {
      return [];
    }
  })();
  try {
    return await Promise.race([ask, giveUp]);
  } finally {
    clearTimeout(timer);
  }
}

const ROOMS_WAIT = 5000;

/**
 * A typed room that equals an existing one becomes that room's exact name:
 * an exact match first (rooms `Study` and `study` can both exist), then one
 * that ignores case and surrounding spaces.
 */
export function canonicalRoom(rooms: string[], typed: string): string {
  const trimmed = typed.trim();
  const wanted = trimmed.toLowerCase();
  return (
    rooms.find((room) => room === typed) ??
    rooms.find((room) => room.toLowerCase() === wanted) ??
    trimmed
  );
}

/** The rooms that contain what is typed. */
export function matchRooms(rooms: string[], typed: string): string[] {
  const wanted = typed.trim().toLowerCase();
  return rooms.filter((room) => room.toLowerCase().includes(wanted));
}
