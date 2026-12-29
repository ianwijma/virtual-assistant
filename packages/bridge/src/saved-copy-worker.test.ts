// @vitest-environment jsdom

import { expect, test } from "vitest";
import { clearSavedCopy, createSavedCopyBridge } from "./saved-copy-worker";

/** A worker that says what the test makes it say. */
function fakeWorker() {
  const posted: unknown[] = [];
  let isEnded = false;
  const worker = Object.assign(new EventTarget(), {
    postMessage: (message: unknown) => posted.push(message),
    terminate: () => {
      isEnded = true;
    },
  });
  return {
    worker: worker as unknown as Worker,
    posted,
    isEnded: () => isEnded,
    say: (data: unknown) =>
      worker.dispatchEvent(new MessageEvent("message", { data })),
  };
}

test("the notices of the core reach the page", () => {
  const { worker, say } = fakeWorker();
  const heard: unknown[] = [];
  createSavedCopyBridge(
    worker,
    { databaseName: "copy", capabilities: {} },
    (failure) => heard.push(failure),
    {
      onStartAgain: () => heard.push("start again"),
      onStartAgainFailed: (failure) => heard.push(failure),
      onOwnRemoval: (answer) => heard.push(answer),
    },
  );
  say({ openFailed: { reason: "damaged", message: "gaps" } });
  say({ ownRemoval: "removed" });
  say({ startAgainFailed: { reason: "full" } });
  say({ startAgain: true });
  expect(heard).toEqual([
    { reason: "damaged", message: "gaps" },
    "removed",
    { reason: "full" },
    "start again",
  ]);
});

test("clearing ends with the worker's answer, and ends the worker", async () => {
  const works = fakeWorker();
  const cleared = clearSavedCopy(works.worker, "copy");
  expect(works.posted).toEqual([{ init: { clear: "copy" } }]);
  works.say({ cleared: true });
  await cleared;
  expect(works.isEnded()).toBe(true);

  const fails = fakeWorker();
  const refused = clearSavedCopy(fails.worker, "copy");
  fails.say({ clearFailed: { reason: "place_taken", message: "open" } });
  await expect(refused).rejects.toMatchObject({
    reason: "place_taken",
    message: "open",
  });
  expect(fails.isEnded()).toBe(true);

  const breaks = fakeWorker();
  const broken = clearSavedCopy(breaks.worker, "copy");
  breaks.worker.dispatchEvent(new Event("error"));
  await expect(broken).rejects.toMatchObject({ reason: "other" });
  expect(breaks.isEnded()).toBe(true);
});
