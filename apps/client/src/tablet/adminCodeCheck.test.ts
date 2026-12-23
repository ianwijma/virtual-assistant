import type { Bridge, Envelope } from "@heem/bridge";
import { expect, test } from "vitest";
import { adminCodeCheckMissing, bridgeAdminCodeCheck } from "./adminCodeCheck";

test("the missing check sends no code and accepts none", async () => {
  expect(await adminCodeCheckMissing.requestCode("a@example.com")).toBe(false);
  expect(await adminCodeCheckMissing.checkCode("a@example.com", "123456")).toBe(
    false,
  );
});

/** The check against a server that answers with one message, or never. */
function checkAgainst(type?: string, body: unknown = {}) {
  const bridge = {
    request: () =>
      type === undefined
        ? new Promise<Envelope>(() => {})
        : Promise.resolve({ type, id: 1, body }),
    on: () => () => {},
  } as unknown as Bridge;
  return bridgeAdminCodeCheck(bridge, 5);
}

const request = (check: ReturnType<typeof checkAgainst>) =>
  check.requestCode("a@example.com");
const enter = (check: ReturnType<typeof checkAgainst>) =>
  check.checkCode("a@example.com", "123456");

test("an accepted code carries how long it holds", async () => {
  expect(await request(checkAgainst("admin_confirmation.code_requested"))).toBe(
    "asked",
  );
  expect(
    await enter(
      checkAgainst("admin_confirmation.accepted", { valid_for_seconds: 300 }),
    ),
  ).toEqual({ result: "accepted", validForSeconds: 300 });
});

test("a refusal gives its reason", async () => {
  for (const reason of ["wrong", "too_many_tries"])
    expect(
      await enter(checkAgainst("admin_confirmation.refused", { reason })),
    ).toEqual({ result: reason });
  expect(
    await request(
      checkAgainst("admin_confirmation.refused", { reason: "too_many_tries" }),
    ),
  ).toBe("too_many_tries");
});

test("a denial or no answer is never taken as accepted", async () => {
  for (const type of ["permission.denied", undefined]) {
    expect(await request(checkAgainst(type))).toBe("unreachable");
    expect(await enter(checkAgainst(type))).toEqual({ result: "unreachable" });
  }
});
