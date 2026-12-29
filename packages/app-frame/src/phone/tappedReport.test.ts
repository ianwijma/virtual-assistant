import type { Bridge, Envelope } from "@heem/bridge";
import { expect, it } from "vitest";
import { reportOfNotification } from "./tappedReport";

it("asks the server for the report, which tells only an admin", async () => {
  const answering = (type: string, body: unknown) =>
    ({
      request: async () => ({ type, id: 2, body }) as Envelope,
    }) as unknown as Bridge;
  const found = answering("feedback.report_found", { report_key: "r" });
  expect(await reportOfNotification(found, "n1")).toBe("r");
  const none = answering("feedback.report_found", {});
  expect(await reportOfNotification(none, "n1")).toBeUndefined();
  const denied = answering("permission.denied", { reason: "no" });
  expect(await reportOfNotification(denied, "n1")).toBeUndefined();
});
