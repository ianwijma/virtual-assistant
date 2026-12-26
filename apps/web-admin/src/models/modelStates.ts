import type { Bridge, ModelState } from "@heem/bridge";
import { askWithLimit } from "@heem/screens/waits";
import { useEffect, useState } from "react";

/** The calls and the live list of the speech models, without a screen. */

export const CONNECTION_LOST =
  "The connection to the server was lost. Try again.";

/**
 * Asks the server for the models (`models.list`), or to download every one
 * that is not in place (`models.download`). The answer, and every later push
 * as a download moves on, arrives as `models.states`: listen with
 * {@link useModelStates}. Rejects with one line when the server refuses.
 */
export async function askModels(
  bridge: Bridge,
  type: "models.list" | "models.download",
) {
  const answer = await bridge.request(type, {});
  if (answer.type === "models.states") return;
  throw new Error(
    answer.type === "permission.denied"
      ? "Only an admin may download the speech models."
      : "The server did not answer about the speech models.",
  );
}

/** How long the server gets to answer one request about the models. */
const ANSWER_WAIT_MS = 10_000;

/**
 * The result of `work`, unless the connection is lost first or the server does
 * not answer in time: then it rejects with {@link CONNECTION_LOST}. A request
 * that was on its way when the connection dropped is never answered, and one
 * sent after the drop is lost without a word, so either would wait for ever.
 */
export async function unlessLost<T>(
  bridge: Bridge,
  work: () => Promise<T>,
  waitMs = ANSWER_WAIT_MS,
): Promise<T> {
  const { answer, giveUp } = askWithLimit(work);
  let timer: ReturnType<typeof setTimeout> | undefined;
  let stop: (() => void) | undefined;
  const lost = new Promise<never>((_, reject) => {
    timer = setTimeout(() => reject(new Error(CONNECTION_LOST)), waitMs);
    // A message kept from before is handed over inside `on`: not a new loss.
    let armed = false;
    stop = bridge.on("session.connect_failed", () => {
      if (armed) reject(new Error(CONNECTION_LOST));
    });
    armed = true;
  });
  lost.catch(() => {});
  try {
    return await Promise.race([answer, lost]);
  } finally {
    giveUp();
    clearTimeout(timer);
    stop?.();
  }
}

/**
 * The state of every model, from the server: the list at first, then each
 * push as a download moves on, and again every time the connection comes
 * back. `undefined` until the server has answered. `problem` holds one line
 * when the last list could not be had. Without a bridge it asks nothing.
 */
export function useModelStates(bridge: Bridge | undefined): {
  models: ModelState[] | undefined;
  problem: string;
} {
  const [models, setModels] = useState<ModelState[] | undefined>();
  const [problem, setProblem] = useState("");
  useEffect(() => {
    if (!bridge) return;
    let alive = true;
    // The answer to a request comes through here too, in the order it was sent.
    const stop = bridge.on("models.states", (body) => {
      if (alive) setModels(body.models);
    });
    const list = () =>
      unlessLost(bridge, () => askModels(bridge, "models.list")).then(
        () => {
          if (alive) setProblem("");
        },
        (error: unknown) => {
          if (alive) {
            setProblem(error instanceof Error ? error.message : String(error));
          }
        },
      );
    // The pushes stopped with the old connection: ask again when it is back.
    // A message kept from before is handed over inside `on`: not a new welcome.
    let armed = false;
    const stopWelcome = bridge.on("session.welcome", () => {
      if (armed) void list();
    });
    armed = true;
    void list();
    return () => {
      alive = false;
      stop();
      stopWelcome();
    };
  }, [bridge]);
  return { models, problem };
}

/**
 * What the admin reads when a download stopped: a sentence to act on, not the
 * server's reason. `names` are the models that failed; `reasons` are the
 * server's words about them, used only to tell a lost connection from the rest.
 * The panel knows no address a model is downloaded from, so it names none.
 */
export function downloadProblem(
  names: string[],
  reasons: string[],
): { heading: string; sentence: string } {
  const subject =
    names.length === 1 ? (names[0] ?? "") : `${names.length} models`;
  // The server's words when the request could not be sent: no connection.
  const noConnection = reasons.some((reason) =>
    reason.includes("error sending request"),
  );
  return noConnection
    ? {
        heading: `Could not download ${subject}.`,
        sentence:
          "No connection to the download server. Check the network and try again.",
      }
    : {
        heading: "",
        sentence: `The download of ${subject} failed. Try again.`,
      };
}
