import type { Bridge } from "@heem/bridge";
import { describe, expect, it } from "vitest";
import { emptyDraft, failed, submit } from "./draft";
import { createFakeVaultApi, createServerVaultApi } from "./index";

/** A bridge that records the requests and answers each with the next reply. */
function fakeBridge(replies: { type: string; body: unknown }[]) {
  const sent: { type: string; body: unknown }[] = [];
  const bridge = {
    request: async (type: string, body: unknown) => {
      sent.push({ type, body });
      return replies.shift();
    },
  } as unknown as Bridge;
  return { bridge, sent };
}

describe("the server vault api", () => {
  it("sends the right messages and sorts the names", async () => {
    const { bridge, sent } = fakeBridge([
      { type: "vault.names", body: { secret_names: ["b_key", "a_key"] } },
      { type: "vault.saved", body: {} },
      { type: "vault.removed", body: { was_stored: true } },
    ]);
    const api = createServerVaultApi(bridge);
    expect(await api.listNames()).toEqual(["a_key", "b_key"]);
    await api.setSecret("a_key", "hunter2");
    await api.removeSecret("a_key");
    expect(sent).toEqual([
      { type: "vault.list_names", body: {} },
      {
        type: "vault.set",
        body: { secret_name: "a_key", secret_value: "hunter2" },
      },
      { type: "vault.remove", body: { secret_name: "a_key" } },
    ]);
  });

  it("rejects with a readable line when the server refuses", async () => {
    const { bridge } = fakeBridge([
      { type: "admin.refused", body: { reason: "invalid_value" } },
    ]);
    await expect(
      createServerVaultApi(bridge).setSecret(" ", "x"),
    ).rejects.toThrow("not valid");
  });
});

describe("the vault draft", () => {
  it("holds no value after sending, also after a failure", () => {
    const typed = { ...emptyDraft, typedName: "k", typedValue: "hunter2" };
    const sent = submit(typed);
    expect(sent.secretValue).toBe("hunter2");
    expect(JSON.stringify(sent.draft)).not.toContain("hunter2");
    expect(sent.draft.waiting).toBe(true);
    const after = failed(sent.draft, "The server refused this.");
    expect(JSON.stringify(after)).not.toContain("hunter2");
    expect(after.waiting).toBe(false);
    expect(after.problem).toBe("The server refused this.");
  });

  it("never gives a value back from the fake vault", async () => {
    const api = createFakeVaultApi(["openrouter_api_key"]);
    await api.setSecret("another_key", "hunter2");
    const names = await api.listNames();
    expect(names).toEqual(["another_key", "openrouter_api_key"]);
    expect(JSON.stringify(names)).not.toContain("hunter2");
  });
});
