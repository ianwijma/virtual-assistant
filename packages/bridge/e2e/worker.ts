// The web app's own worker, with two additions for the test.
import "../src/saved-copy-worker-entry";
import { type PauseRequest, STANDING_STILL } from "./worker-pause";

// A pulse: it tells the page the time ten times a second. A gap in those times
// shows that the worker stood still, also when the page gets them later.
setInterval(() => self.postMessage({ pulseAt: Date.now() }), 100);

// A pause: it blocks this thread until the page wakes it. The core passes over
// this message, and has had every message that was sent before it.
self.addEventListener("message", ({ data }) => {
  if (!(data?.workerState instanceof Int32Array)) return;
  const { workerState } = data as PauseRequest;
  Atomics.store(workerState, 0, STANDING_STILL);
  Atomics.wait(workerState, 0, STANDING_STILL);
});
