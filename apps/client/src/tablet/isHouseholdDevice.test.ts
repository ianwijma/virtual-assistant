import { expect, test } from "vitest";
import { isHouseholdDevice } from "./isHouseholdDevice";

test("a phone or tablet the server calls the household's is one", () => {
  expect(isHouseholdDevice("phone", true)).toBe(true);
  expect(isHouseholdDevice("tablet", true)).toBe(true);
  expect(isHouseholdDevice("phone", false)).toBe(false);
  expect(isHouseholdDevice("phone", undefined)).toBe(false);
  expect(isHouseholdDevice("desktop", true)).toBe(false);
});
