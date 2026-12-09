// The AI providers interface is not in the protocol yet. The pages are built
// against this fake until the server part and its messages exist.

/** The four providers, named as `setup.ai_provider` names them. */
export type ProviderName = "claude_code" | "codex" | "openrouter" | "ollama";

/** One provider the server knows, and whether an admin has set it up. */
export type AiProvider = {
  providerName: ProviderName;
  title: string;
  description: string;
  /** True when an assistant can be given this provider. */
  setUp: boolean;
  /** How it is set up: a key in the vault, a vendor sign-in, or an address. */
  setUpWith: "key" | "sign_in" | "address";
};

/** The address Ollama listens on by default. */
export const DEFAULT_OLLAMA_ADDRESS = "http://localhost:11434";

export interface AiProvidersApi {
  list(): Promise<AiProvider[]>;
  /** Keeps the OpenRouter key in the vault (`openrouter_api_key`). */
  saveKey(providerName: ProviderName, key: string): Promise<AiProvider>;
  /** Keeps the address Ollama is reached at on the home network. */
  saveAddress(providerName: ProviderName, address: string): Promise<AiProvider>;
  /** Signs in to a vendor's subscription, Claude or Codex. */
  signIn(providerName: ProviderName): Promise<AiProvider>;
  signOut(providerName: ProviderName): Promise<AiProvider>;
}

/** Providers an assistant can be given: those set up on the server. */
export function usableProviders(providers: readonly AiProvider[]) {
  return providers.filter((provider) => provider.setUp);
}

/** A fake that keeps the providers in memory. OpenRouter is set up, as after the set-up. */
export function createFakeAiProvidersApi(): AiProvidersApi {
  const providers: AiProvider[] = [
    {
      providerName: "claude_code",
      title: "Claude",
      description: "A Claude subscription, through Claude Code.",
      setUp: false,
      setUpWith: "sign_in",
    },
    {
      providerName: "codex",
      title: "Codex",
      description: "A ChatGPT subscription, through Codex.",
      setUp: false,
      setUpWith: "sign_in",
    },
    {
      providerName: "openrouter",
      title: "OpenRouter",
      description: "Many models, paid per use with a key.",
      setUp: true,
      setUpWith: "key",
    },
    {
      providerName: "ollama",
      title: "Ollama",
      description: "Local and private, on the home network.",
      setUp: false,
      setUpWith: "address",
    },
  ];
  const find = (providerName: ProviderName) => {
    const provider = providers.find((one) => one.providerName === providerName);
    if (!provider) throw new Error(`No provider ${providerName}`);
    return provider;
  };
  return {
    list: async () => providers.map((provider) => ({ ...provider })),
    async saveKey(providerName, key) {
      const provider = find(providerName);
      provider.setUp = key.trim() !== "";
      return { ...provider };
    },
    async saveAddress(providerName, address) {
      const provider = find(providerName);
      provider.setUp = address.trim() !== "";
      return { ...provider };
    },
    async signIn(providerName) {
      const provider = find(providerName);
      provider.setUp = true;
      return { ...provider };
    },
    async signOut(providerName) {
      const provider = find(providerName);
      provider.setUp = false;
      return { ...provider };
    },
  };
}
