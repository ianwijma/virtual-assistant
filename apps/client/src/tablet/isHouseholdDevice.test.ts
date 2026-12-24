import { expect, test } from "vitest";
import { isHouseholdDevice } from "./isHouseholdDevice";

test("a phone or tablet without a person is a household device", () => {
  expect(isHouseholdDevice("phone", undefined)).toBe(true);
  expect(isHouseholdDevice("tablet", undefined)).toBe(true);
  expect(isHouseholdDevice("phone", "person-1")).toBe(false);
  expect(isHouseholdDevice("desktop", undefined)).toBe(false);
});
