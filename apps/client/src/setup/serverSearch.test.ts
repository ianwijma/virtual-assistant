import { expect, test } from "vitest";
import { canChoose, type FoundServer, firstChoosable } from "./serverSearch";

function server(address: string, protocolCompatible: boolean): FoundServer {
  return {
    householdName: "Home",
    address,
    fingerprint: "fp",
    protocolCompatible,
  };
}

test("a server that needs an update cannot be chosen, and is never picked first", () => {
  const old = server("old.local", false);
  const current = server("new.local", true);
  expect(canChoose(old)).toBe(false);
  expect(canChoose(current)).toBe(true);
  expect(firstChoosable([old, current])).toBe(current);
  expect(firstChoosable([old])).toBeUndefined();
});
