import type { Bridge } from "@heem/bridge";
import { accentFromWire, accentToWire, type StoredAccent } from "@heem/screens";

/** One line for a reply that is not the one asked for. */
function refusal(answer: { type: string }): Error {
  return new Error(
    answer.type === "permission.denied"
      ? "Only an admin may use the Appearance page."
      : "The server did not answer as expected.",
  );
}

/** The calls of the household Appearance page. */
export type HouseholdAccentApi = {
  /** The household's accent, or undefined when none is set. */
  readAccent(): Promise<StoredAccent | undefined>;
  writeAccent(accent: StoredAccent): Promise<void>;
  /** Called when the connection is back. Returns a function that stops it. */
  onReconnect(listener: () => void): () => void;
};

/** The household accent on the real server. Rejects with one line when refused. */
export function createServerHouseholdAccentApi(
  bridge: Bridge,
): HouseholdAccentApi {
  const owner = { type: "household" } as const;
  return {
    async readAccent() {
      const answer = await bridge.request("settings.read", {
        owner,
        setting_keys: ["accent"],
      });
      if (answer.type !== "settings.values") throw refusal(answer);
      const { values } = answer.body as {
        values: { setting_key: string; value: unknown }[];
      };
      return accentFromWire(
        values.find((one) => one.setting_key === "accent")?.value,
      );
    },
    async writeAccent(accent) {
      const answer = await bridge.request("settings.write", {
        owner,
        values: [{ setting_key: "accent", value: accentToWire(accent) }],
      });
      if (answer.type !== "settings.written") throw refusal(answer);
      const { denied } = answer.body as { denied: string[] };
      if (denied.length > 0) {
        throw new Error("The server did not save the accent.");
      }
    },
    onReconnect(listener) {
      // A welcome kept from before is handed over inside `on`: not a new one.
      let armed = false;
      const stop = bridge.on("session.welcome", () => {
        if (armed) listener();
      });
      armed = true;
      return stop;
    },
  };
}

/** The household accent kept in memory, for the dev mock. */
export function createFakeHouseholdAccentApi(): HouseholdAccentApi {
  let kept: StoredAccent | undefined;
  return {
    readAccent: async () => kept,
    async writeAccent(accent) {
      kept = accent;
    },
    onReconnect: () => () => {},
  };
}
