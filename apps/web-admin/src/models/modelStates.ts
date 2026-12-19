import type { Bridge, ModelState } from "@heem/bridge";
import { useEffect, useState } from "react";

/** The calls and the live list of the speech models, without a screen. */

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

/**
 * The state of every model, from the server: the list at first, then each
 * push as a download moves on. `undefined` until the server has answered.
 * `problem` holds one line when the first list could not be had.
 */
export function useModelStates(bridge: Bridge): {
  models: ModelState[] | undefined;
  problem: string;
} {
  const [models, setModels] = useState<ModelState[] | undefined>();
  const [problem, setProblem] = useState("");
  useEffect(() => {
    let alive = true;
    // The answer to a request comes through here too, in the order it was sent.
    const stop = bridge.on("models.states", (body) => {
      if (alive) setModels(body.models);
    });
    askModels(bridge, "models.list").catch((error: unknown) => {
      if (alive) {
        setProblem(error instanceof Error ? error.message : String(error));
      }
    });
    return () => {
      alive = false;
      stop();
    };
  }, [bridge]);
  return { models, problem };
}
