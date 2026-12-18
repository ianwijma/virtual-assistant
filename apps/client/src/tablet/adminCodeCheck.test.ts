import { expect, test } from "vitest";
import { adminCodeCheckMissing } from "./adminCodeCheck";

test("the missing check sends no code and accepts none", async () => {
  expect(await adminCodeCheckMissing.requestCode("a@example.com")).toBe(false);
  expect(await adminCodeCheckMissing.checkCode("a@example.com", "123456")).toBe(
    false,
  );
});
