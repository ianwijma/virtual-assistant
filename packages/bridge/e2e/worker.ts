// The web app's own worker, with a pulse beside it: it tells the page the time
// ten times a second. A gap in those times shows that the worker stood still,
// also when the page gets them later.
import "../src/saved-copy-worker-entry";

setInterval(() => self.postMessage({ pulseAt: Date.now() }), 100);
