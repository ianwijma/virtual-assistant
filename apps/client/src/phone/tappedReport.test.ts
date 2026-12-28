// @vitest-environment jsdom

import type { Bridge, Envelope } from "@heem/bridge";
import { afterEach, expect, it, vi } from "vitest";
import { reportOfNotification, watchTappedNotification } from "./tappedReport";

afterEach(() => {
  window.HeemTapped = undefined;
});

/** The shell: a touch on a notification, taken once. */
function touch(id: string) {
  let left = id;
  window.HeemTapped = {
    take() {
      const taken = left;
      left = "";
      return taken;
    },
  };
}

it("tells of the touch that started the app, and of each later one, once", () => {
  const onTap = vi.fn();
  touch("n1");
  const stop = watchTappedNotification(onTap);
  window.dispatchEvent(new Event("heem-notification-tapped"));
  expect(onTap.mock.calls).toEqual([["n1"]]);
  touch("n2");
  window.dispatchEvent(new Event("heem-notification-tapped"));
  expect(onTap.mock.calls).toEqual([["n1"], ["n2"]]);
  stop();
  touch("n3");
  window.dispatchEvent(new Event("heem-notification-tapped"));
  expect(onTap).toHaveBeenCalledTimes(2);
});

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
