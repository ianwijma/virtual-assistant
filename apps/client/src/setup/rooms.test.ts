import type { Bridge } from "@heem/bridge";
import { expect, test } from "vitest";
import { findRooms } from "./rooms";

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

test("findRooms returns no rooms when the server denies it", async () => {
  const bridge = bridgeAnswering("permission.denied", {});
  expect(await findRooms(bridge)).toEqual([]);
});
