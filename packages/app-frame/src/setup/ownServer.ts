import type { Bridge, Envelope } from "@heem/bridge";

/** How long a question waits for a connection that is away. */
export const RECONNECT_WAIT_MS = 10_000;

/** One line for a person. As text it is that line alone. */
export class SetupProblem extends Error {
  override toString() {
    return this.message;
  }
}

const connectionLost = () =>
  new SetupProblem("The connection to the server was lost. Try again.");

/** The one server of a page that came from it. */
export interface OwnServer {
  /**
   * The bridge for the set-up. The core never answers a question whose
   * connection was lost, so here it fails. One that is asked while there is no
   * connection waits for the next one.
   */
  bridge: Bridge;
  /**
   * Waits for a connection and gives its number. A new one knows nothing of a
   * code or an invite that was accepted on another.
   */
  connection(): Promise<number>;
  /** Go on with a new connection, which knows nothing of what was accepted. */
  connectAnew(): void;
  /** Follow the connection. Gives the way to stop. */
  follow(): () => void;
}

/** `bridge` is connected: the set-up opens after a welcome. */
export function createOwnServer(bridge: Bridge): OwnServer {
  let connections = 1;
  let isConnected = true;
  // Those who wait for the connection to come, and those who hear that it went.
  const waiting = new Set<() => void>();
  const asked = new Set<() => void>();
  const tell = (all: Set<() => void>) => {
    const told = [...all];
    all.clear();
    for (const listener of told) listener();
  };

  const connection = () =>
    new Promise<number>((resolve, reject) => {
      if (isConnected) return resolve(connections);
      const isBack = () => {
        clearTimeout(late);
        resolve(connections);
      };
      const late = setTimeout(() => {
        waiting.delete(isBack);
        reject(connectionLost());
      }, RECONNECT_WAIT_MS);
      waiting.add(isBack);
      bridge.send("session.retry", {});
    });

  const request: Bridge["request"] = async (type, body) => {
    await connection();
    return new Promise<Envelope>((resolve, reject) => {
      const isLost = () => reject(connectionLost());
      asked.add(isLost);
      bridge
        .request(type, body)
        .then(resolve, reject)
        .finally(() => asked.delete(isLost));
    });
  };

  return {
    bridge: { ...bridge, request },
    connection,
    connectAnew() {
      isConnected = false;
      tell(asked);
      bridge.send("session.connect", { address: window.location.host });
    },
    follow() {
      const stops = [
        bridge.on("session.connect_failed", () => {
          isConnected = false;
          tell(asked);
        }),
        bridge.on("session.welcome", () => {
          connections += 1;
          isConnected = true;
          tell(waiting);
        }),
      ];
      return () => {
        for (const stop of stops) stop();
      };
    },
  };
}
