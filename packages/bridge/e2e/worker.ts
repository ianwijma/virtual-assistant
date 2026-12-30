// The web app's own worker, with three additions for the test.
import "../src/saved-copy-worker-entry";
import { type PauseRequest, STANDING_STILL } from "./worker-pause";

// It tells the page of every WebSocket it opens: a test can not see those of a
// worker from outside.
self.WebSocket = class extends WebSocket {
  constructor(address: string | URL) {
    super(address);
    self.postMessage({ socketAddress: String(address) });
  }
};

// A pulse: it tells the page the time ten times a second. A gap in those times
// shows that the worker stood still, also when the page gets them later.
setInterval(() => self.postMessage({ pulseAt: Date.now() }), 100);

/** Block this thread until the page wakes it. */
function standStill(workerState: Int32Array) {
  Atomics.store(workerState, 0, STANDING_STILL);
  Atomics.wait(workerState, 0, STANDING_STILL);
}

function standStillAfterNextCommit(workerState: Int32Array) {
  const commit = IDBTransaction.prototype.commit;
  IDBTransaction.prototype.commit = function () {
    commit.call(this);
    if (this.mode !== "readwrite") return;
    IDBTransaction.prototype.commit = commit;
    standStill(workerState);
  };
}

// The core passes over this message. It has had every message that was sent
// before it, and gets the later ones after it.
self.addEventListener("message", ({ data }) => {
  if (!(data?.workerState instanceof Int32Array)) return;
  const { workerState, moment } = data as PauseRequest;
  if (moment === "now") standStill(workerState);
  else standStillAfterNextCommit(workerState);
});
