// @vitest-environment jsdom

import { afterEach, expect, test } from "vitest";
import { createWorkerBridge } from "./worker";

afterEach(() => sessionStorage.clear());

test("the core of the admin panel gets back what it kept in the tab", () => {
  const posted: unknown[] = [];
  const worker = Object.assign(new EventTarget(), {
    postMessage: (message: unknown) => posted.push(message),
    terminate: () => {},
  });

  const first = createWorkerBridge(worker as unknown as Worker);
  worker.dispatchEvent(
    new MessageEvent("message", { data: { tabStorage: "kept" } }),
  );
  first.close();
  expect(sessionStorage.getItem("heem.tab")).toBe("kept");

  createWorkerBridge(worker as unknown as Worker);
  expect(posted).toEqual([
    { init: { tabStorage: null } },
    { init: { tabStorage: "kept" } },
  ]);
});
