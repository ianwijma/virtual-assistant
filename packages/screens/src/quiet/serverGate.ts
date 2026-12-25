import type { Bridge } from "@heem/bridge";
import { isLocalMessage } from "./quietState";

/**
 * What happens to the requests to the server while the connection is lost:
 *
 * - `reached`: they go out.
 * - `mending`: the connection is expected back in a moment. They wait for it.
 * - `away`: the panel says that home cannot be reached. They are rejected.
 */
type GateState = "reached" | "mending" | "away";

export type ServerGate = {
  /** The connection is lost: what is unanswered is rejected, what comes waits. */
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
  let waiting: { go: () => void; reject: (error: Error) => void }[] = [];
  const request = bridge.request.bind(bridge);
  const cut = (reject: (error: Error) => void) => {
    cutOff = true;
    reject(new Error("Home cannot be reached."));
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
      else if (state === "mending") waiting.push({ go, reject });
      else cut(reject);
    });
  };
  const gate: ServerGate = {
    lose() {
      if (state === "reached") state = "mending";
      const lost = [...unanswered];
      unanswered.clear();
      for (const reject of lost) cut(reject);
    },
    giveUp() {
      state = "away";
      const given = waiting;
      waiting = [];
      for (const { reject } of given) cut(reject);
    },
    open() {
      state = "reached";
      cutOff = false;
      const held = waiting;
      waiting = [];
      for (const { go } of held) go();
    },
    unansweredCount: () => unanswered.size,
    cutOff: () => cutOff,
  };
  gates.set(bridge, gate);
  return gate;
}
