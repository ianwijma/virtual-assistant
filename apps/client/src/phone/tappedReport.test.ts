// @vitest-environment jsdom

import type { Bridge } from "@heem/bridge";
import { afterEach, expect, it, vi } from "vitest";
import { watchTappedReport } from "./tappedReport";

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

function fakeBridge() {
  const listeners = new Map<string, (body: unknown) => void>();
  const bridge = {
    on(type: string, listener: (body: unknown) => void) {
      listeners.set(type, listener);
      return () => listeners.delete(type);
    },
  } as unknown as Bridge;
  const deliver = (notification_id: string, feedback_report_key?: string) =>
    listeners.get("notifications.delivered")?.({
      notification: { notification_id, feedback_report_key },
    });
  return { bridge, deliver };
}

it("a touch that starts the app opens its report once it is known", () => {
  const { bridge, deliver } = fakeBridge();
  const onReport = vi.fn();
  touch("n1");
  watchTappedReport(bridge, onReport);
  deliver("n2", "other");
  expect(onReport).not.toHaveBeenCalled();
  deliver("n1", "report");
  deliver("n1", "report");
  expect(onReport.mock.calls).toEqual([["report"]]);
});

it("a touch while the app is open opens a report, and nothing for the rest", () => {
  const { bridge, deliver } = fakeBridge();
  const onReport = vi.fn();
  watchTappedReport(bridge, onReport);
  deliver("n1", "report");
  deliver("n2");
  touch("n2");
  window.dispatchEvent(new Event("heem-notification-tapped"));
  expect(onReport).not.toHaveBeenCalled();
  touch("n1");
  window.dispatchEvent(new Event("heem-notification-tapped"));
  expect(onReport.mock.calls).toEqual([["report"]]);
});
