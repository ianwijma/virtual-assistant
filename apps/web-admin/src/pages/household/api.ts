import type { Bridge } from "@heem/bridge";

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
  readAccentName(): Promise<string | undefined>;
  writeAccentName(name: string): Promise<void>;
  /** Called when the connection is back. Returns a function that stops it. */
  onReconnect(listener: () => void): () => void;
};

/** The household accent on the real server. Rejects with one line when refused. */
export function createServerHouseholdAccentApi(
  bridge: Bridge,
): HouseholdAccentApi {
  const owner = { type: "household" } as const;
  return {
    async readAccentName() {
      const answer = await bridge.request("settings.read", {
        owner,
        setting_keys: ["accent"],
      });
      if (answer.type !== "settings.values") throw refusal(answer);
      const { values } = answer.body as {
        values: { setting_key: string; value: unknown }[];
      };
      const stored = values.find((one) => one.setting_key === "accent")
        ?.value as { accent_name?: unknown } | null | undefined;
      return typeof stored?.accent_name === "string"
        ? stored.accent_name
        : undefined;
    },
    async writeAccentName(name) {
      const answer = await bridge.request("settings.write", {
        owner,
        values: [{ setting_key: "accent", value: { accent_name: name } }],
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
  let accentName: string | undefined;
  return {
    readAccentName: async () => accentName,
    async writeAccentName(name) {
      accentName = name;
    },
    onReconnect: () => () => {},
  };
}
