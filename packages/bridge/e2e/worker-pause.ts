// How the page makes its worker stand still, and wakes it. A tab that the
// browser pauses does the same, but a test can not make the browser do that to
// a worker.

/** The page's message to the worker: stand still until this says to run. */
export interface PauseRequest {
  /** One number, `RUNNING` or `STANDING_STILL`, that both sides see. */
  workerState: Int32Array;
}

export const RUNNING = 0;
export const STANDING_STILL = 1;
