// @vitest-environment jsdom

import { afterEach, expect, test } from "vitest";
import { createWorkerBridge } from "./worker";

afterEach(() => sessionStorage.clear());

test("the web app neither reads nor changes what the admin panel keeps in the tab", () => {
  sessionStorage.setItem("heem.tab", "of the panel");
  const posted: unknown[] = [];
  const worker = Object.assign(new EventTarget(), {
    postMessage: (message: unknown) => posted.push(message),
    terminate: () => {},
  });
  const say = (data: unknown) =>
    worker.dispatchEvent(new MessageEvent("message", { data }));

  const first = createWorkerBridge(worker as unknown as Worker, "web_app");
  expect(posted).toEqual([{ init: { tabStorage: null, page: "web_app" } }]);
  say({ tabStorage: "of the web app" });
  first.close();
  expect(sessionStorage.getItem("heem.tab")).toBe("of the panel");

  createWorkerBridge(worker as unknown as Worker, "web_app");
  expect(posted[1]).toEqual({
    init: { tabStorage: "of the web app", page: "web_app" },
  });
  createWorkerBridge(worker as unknown as Worker, "admin_panel");
  expect(posted[2]).toEqual({
    init: { tabStorage: "of the panel", page: "admin_panel" },
  });
});
