import type { Bridge } from "@heem/bridge";
import { isLocalMessage } from "./quietState";
import { onWelcome } from "./welcome";

/**
 * What happens to the requests to the server while the connection is lost:
 *
 * - `reached`: they go out.
 * - `mending`: the connection is expected back in a moment. They wait for it.
 * - `away`: the panel says that home cannot be reached. They are rejected.
 */
type GateState = "reached" | "mending" | "away";

/**
 * How long a request waits for the connection. Shorter than any caller waits
 * for its answer (10 seconds): one that was given up must never go out later.
 */
const REQUEST_WAIT_MS = 5000;

export type ServerGate = {
  /**
   * The connection is lost, or another try failed. What is unanswered and what
   * waits is rejected: their callers may give up now too. What comes waits.
   */
  lose(): void;
  /** It is not back in time: what waits is rejected, and what comes too. */
  giveUp(): void;
  /** It is back: what waits goes out, in order. */
  open(): void;
  /** How many requests the server has not answered. */
  unansweredCount(): number;
  /** Whether a request was rejected since the last `open`. */
  cutOff(): boolean;
};

type WaitingRequest = {
  go: () => void;
  reject: (error: Error) => void;
  timer: ReturnType<typeof setTimeout>;
};

const gates = new WeakMap<Bridge, ServerGate>();

/**
 * Puts a gate before the requests to the server, by wrapping the bridge: the
 * reply of an unanswered one is lost with its connection, and a page that
 * waits for it would wait for ever.
 */
export function serverGate(bridge: Bridge): ServerGate {
  const known = gates.get(bridge);
  if (known) return known;
  let state: GateState = "reached";
  let cutOff = false;
  const unanswered = new Set<(error: Error) => void>();
  const waiting = new Set<WaitingRequest>();
  const request = bridge.request.bind(bridge);
  const cut = (reject: (error: Error) => void) => {
    cutOff = true;
    reject(new Error("Home cannot be reached."));
  };
  const takeWaiting = () => {
    const taken = [...waiting];
    waiting.clear();
    for (const { timer } of taken) clearTimeout(timer);
    return taken;
  };
  bridge.request = (type, body) => {
    // The page's own core answers these, connection or not.
    if (isLocalMessage(type)) return request(type, body);
    return new Promise((resolve, reject) => {
      const go = () => {
        unanswered.add(reject);
        request(type, body)
          .then(resolve, reject)
          .finally(() => unanswered.delete(reject));
      };
      if (state === "reached") go();
      else if (state === "away") cut(reject);
      else {
        const held: WaitingRequest = {
          go,
          reject,
          timer: setTimeout(() => {
            waiting.delete(held);
            cut(reject);
          }, REQUEST_WAIT_MS),
        };
        waiting.add(held);
      }
    });
  };
  // Made before any other listener for the welcome: what they ask the server
  // waits for `open`, which comes once it is known that the welcome is for the
  // same person.
  onWelcome(bridge, () => {
    if (state === "away") state = "mending";
  });
  const gate: ServerGate = {
    lose() {
      if (state === "reached") state = "mending";
      const lost = [...unanswered];
      unanswered.clear();
      for (const reject of lost) cut(reject);
      for (const { reject } of takeWaiting()) cut(reject);
    },
    giveUp() {
      state = "away";
      for (const { reject } of takeWaiting()) cut(reject);
    },
    open() {
      state = "reached";
      cutOff = false;
      for (const { go } of takeWaiting()) go();
    },
    unansweredCount: () => unanswered.size,
    cutOff: () => cutOff,
  };
  gates.set(bridge, gate);
  return gate;
}
