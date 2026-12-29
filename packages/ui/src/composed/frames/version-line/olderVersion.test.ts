import { expect, test } from "vitest";
import { olderVersion } from "./olderVersion";

test("the older of the app and the server is named", () => {
  expect(olderVersion("0.0.1-rc.5", "0.0.1-rc.6")).toBe("app");
  expect(olderVersion("0.0.1-rc.10", "0.0.1-rc.9")).toBe("server");
  // A finished version comes after its candidates.
  expect(olderVersion("0.0.1", "0.0.1-rc.9")).toBe("server");
  expect(olderVersion("0.1.0", "0.1.0")).toBeUndefined();
  expect(olderVersion("development", "0.1.0")).toBeUndefined();
});
