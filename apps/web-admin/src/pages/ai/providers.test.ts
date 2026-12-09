import { describe, expect, it } from "vitest";
import { createFakeAiProvidersApi, usableProviders } from "./api";

describe("AI providers fake", () => {
  it("an empty key leaves the provider not set up", async () => {
    const api = createFakeAiProvidersApi();
    const saved = await api.saveKey("openrouter", "  ");
    expect(saved.setUp).toBe(false);
  });

  it("signing in sets up the provider", async () => {
    const api = createFakeAiProvidersApi();
    const signedIn = await api.signIn("claude_code");
    expect(signedIn.setUp).toBe(true);
  });

  it("saving an address sets up Ollama", async () => {
    const api = createFakeAiProvidersApi();
    const saved = await api.saveAddress("ollama", "http://localhost:11434");
    expect(saved.setUp).toBe(true);
  });

  it("usableProviders keeps only those set up", async () => {
    const api = createFakeAiProvidersApi();
    const names = usableProviders(await api.list()).map(
      (one) => one.providerName,
    );
    expect(names).toEqual(["openrouter"]);
  });
});
