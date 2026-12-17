import { expect, test } from "vitest";
import { defaultBarKeys, placeInSlot } from "./areas";
import {
  keysToPinnedAreas,
  listSlotKey,
  pinnedAreasToKeys,
  resolveBarKeys,
} from "./pinnedAreas";

test("a list in a slot is saved as a pinned list and read back", () => {
  const keys = placeInSlot(defaultBarKeys, 2, listSlotKey("shopping-1"));
  expect(keys).toEqual(["overview", "list:shopping-1", "timeline", "chat"]);

  const saved = keysToPinnedAreas(keys);
  expect(saved[1]).toEqual({
    pin_position: 2,
    pinned_kind: "list",
    pinned_key: "shopping-1",
  });
  expect(pinnedAreasToKeys(JSON.parse(JSON.stringify(saved)))).toEqual(keys);
});

test("a list that is gone falls back to the default of its place", () => {
  const keys = ["overview", "list:gone", "timeline", "chat"];
  expect(resolveBarKeys(keys, new Set(["other"]))).toEqual(defaultBarKeys);
  expect(resolveBarKeys(keys, new Set(["gone"]))).toEqual(keys);
});
