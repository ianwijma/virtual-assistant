import type { Bridge } from "@heem/bridge";

/** The calls of the vault page. Only names go out; a value goes in and is gone. */
export type VaultApi = {
  listNames(): Promise<string[]>;
  setSecret(secretName: string, secretValue: string): Promise<void>;
  removeSecret(secretName: string): Promise<void>;
};

function sorted(names: string[]): string[] {
  return [...names].sort((a, b) => a.localeCompare(b));
}

/** One line for a reply that is not the one asked for. */
function refusal(answer: { type: string; body: unknown }): Error {
  if (answer.type === "permission.denied") {
    return new Error("Only an admin may use the vault.");
  }
  const { reason, detail } = (answer.body ?? {}) as {
    reason?: string;
    detail?: string;
  };
  if (answer.type === "admin.refused") {
    return new Error(
      reason === "invalid_value"
        ? "The name or the value is not valid."
        : `The server refused this${detail ? `: ${detail}` : "."}`,
    );
  }
  return new Error("The server did not answer as expected.");
}

/** The vault of the real server. Rejects with one line when it refuses. */
export function createServerVaultApi(bridge: Bridge): VaultApi {
  return {
    async listNames() {
      const answer = await bridge.request("vault.list_names", {});
      if (answer.type !== "vault.names") throw refusal(answer);
      const body = answer.body as { secret_names?: string[] };
      return sorted(body.secret_names ?? []);
    },
    async setSecret(secretName, secretValue) {
      const answer = await bridge.request("vault.set", {
        secret_name: secretName,
        secret_value: secretValue,
      });
      if (answer.type !== "vault.saved") throw refusal(answer);
    },
    async removeSecret(secretName) {
      const answer = await bridge.request("vault.remove", {
        secret_name: secretName,
      });
      if (answer.type !== "vault.removed") throw refusal(answer);
    },
  };
}

/** A vault in memory, for the mock. It keeps values but never gives them back. */
export function createFakeVaultApi(initialNames: string[] = []): VaultApi {
  const stored = new Map<string, string>(
    initialNames.map((name) => [name, ""]),
  );
  return {
    async listNames() {
      return sorted([...stored.keys()]);
    },
    async setSecret(secretName, secretValue) {
      if (secretName.trim() === "") {
        throw new Error("The name or the value is not valid.");
      }
      stored.set(secretName, secretValue);
    },
    async removeSecret(secretName) {
      stored.delete(secretName);
    },
  };
}
