import type { Bridge, RoomsListed } from "@heem/bridge";

/**
 * The names of the household's rooms, asked from the server. Any other answer
 * (a refusal, for one) or a failed request gives no list (`null`).
 */
export async function findRooms(bridge: Bridge): Promise<string[] | null> {
  try {
    const answer = await bridge.request("rooms.list", {});
    if (answer.type !== "rooms.listed") return null;
    return (answer.body as RoomsListed).rooms.map((room) => room.room_name);
  } catch {
    return null;
  }
}

/** The list, or `null` when none came within `waitMs`. */
async function listWithin(
  list: Promise<string[] | null>,
  waitMs: number,
): Promise<string[] | null> {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const timeout = new Promise<null>((resolve) => {
    timer = setTimeout(() => resolve(null), waitMs);
  });
  try {
    return await Promise.race([list.catch(() => null), timeout]);
  } finally {
    clearTimeout(timer);
  }
}

/**
 * The room to register with. The server matches room names exactly, so a typed
 * room is matched against the server's rooms first: the pending list is
 * awaited, and asked again once when it did not come. No typed room is no
 * room. Throws when the rooms cannot be had.
 */
export async function roomForRegistering(
  pending: Promise<string[] | null>,
  askAgain: () => Promise<string[] | null>,
  typed: string,
  waitMs = 10000,
): Promise<string> {
  if (typed.trim() === "") return "";
  const list =
    (await listWithin(pending, waitMs)) ??
    (await listWithin(askAgain(), waitMs));
  if (!list) throw new Error("Could not get the household's rooms. Try again.");
  return canonicalRoom(list, typed);
}

/**
 * A typed room that equals an existing one becomes that room's exact name:
 * the raw text first (rooms `Study` and `study` can both exist), then the
 * trimmed text, then the trimmed text ignoring case.
 */
export function canonicalRoom(rooms: string[], typed: string): string {
  const trimmed = typed.trim();
  const wanted = trimmed.toLowerCase();
  return (
    rooms.find((room) => room === typed) ??
    rooms.find((room) => room === trimmed) ??
    rooms.find((room) => room.toLowerCase() === wanted) ??
    trimmed
  );
}

/** The rooms that contain what is typed. */
export function matchRooms(rooms: string[], typed: string): string[] {
  const wanted = typed.trim().toLowerCase();
  return rooms.filter((room) => room.toLowerCase().includes(wanted));
}
