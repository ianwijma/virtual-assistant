import type { Bridge } from "@heem/bridge";
import { expect, test, vi } from "vitest";
import { canonicalRoom, findRooms, roomForRegistering } from "./rooms";

/** A bridge whose `request` answers with the given envelope. */
function bridgeAnswering(type: string, body: unknown): Bridge {
  return { request: async () => ({ type, body }) } as unknown as Bridge;
}

test("findRooms returns the names of the rooms the server lists", async () => {
  const bridge = bridgeAnswering("rooms.listed", {
    rooms: [
      { room: "kitchen", room_name: "Kitchen" },
      { room: "study", room_name: "Study" },
    ],
  });
  expect(await findRooms(bridge)).toEqual(["Kitchen", "Study"]);
});

test("findRooms gives the names when the server answers late", async () => {
  vi.useFakeTimers();
  try {
    const bridge = {
      request: () =>
        new Promise((resolve) =>
          setTimeout(
            () =>
              resolve({
                type: "rooms.listed",
                body: { rooms: [{ room: "study", room_name: "Study" }] },
              }),
            6000,
          ),
        ),
    } as unknown as Bridge;
    const rooms = findRooms(bridge);
    await vi.advanceTimersByTimeAsync(6000);
    expect(await rooms).toEqual(["Study"]);
  } finally {
    vi.useRealTimers();
  }
});

test("canonicalRoom prefers the exact name over a case-insensitive one", () => {
  const rooms = ["Study", "study"];
  expect(canonicalRoom(rooms, "study")).toBe("study");
  expect(canonicalRoom(rooms, "STUDY")).toBe("Study");
  expect(canonicalRoom(rooms, " study ")).toBe("study");
  expect(canonicalRoom(rooms, " nursery ")).toBe("nursery");
});

test("findRooms returns no list when the server denies it", async () => {
  const bridge = bridgeAnswering("permission.denied", {});
  expect(await findRooms(bridge)).toBeNull();
});

test("a room typed before the list arrives is matched when it does", async () => {
  vi.useFakeTimers();
  try {
    const pending = new Promise<string[]>((resolve) =>
      setTimeout(() => resolve(["Kitchen"]), 3000),
    );
    const room = roomForRegistering(pending, async () => null, "kitchen");
    await vi.advanceTimersByTimeAsync(3000);
    expect(await room).toBe("Kitchen");
  } finally {
    vi.useRealTimers();
  }
});

test("no list twice is an error", async () => {
  await expect(
    roomForRegistering(Promise.resolve(null), async () => null, "kitchen"),
  ).rejects.toThrow("Could not get the household's rooms. Try again.");
});

test("no typed room is no room", async () => {
  expect(
    await roomForRegistering(Promise.resolve(null), async () => null, "  "),
  ).toBe("");
});
