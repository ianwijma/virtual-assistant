import { expect, test } from "vitest";
import { adminCodeCheckMissing } from "./adminCodeCheck";

test("the missing check accepts no code", async () => {
  expect(await adminCodeCheckMissing("123456")).toBe(false);
});
