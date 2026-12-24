// The AI providers interface of the pages. `createServerAiProvidersApi` speaks
// to the real server; the fake serves previews and tests.

import type { BackgroundModelState, Bridge } from "@heem/bridge";
import { ask } from "../assistants/ask";

/** The four providers, named as `setup.ai_provider` names them. */
export type ProviderName = "claude_code" | "codex" | "openrouter" | "ollama";

/** One provider the server knows, and whether an admin has set it up. */
export type AiProvider = {
  providerName: ProviderName;
  title: string;
  description: string;
  /** True when an assistant can be given this provider. */
  setUp: boolean;
  /** Set up, but the server's last test of it failed. */
  failing?: boolean;
  /** How it is set up: a key in the vault, a vendor sign-in, or an address. */
  setUpWith: "key" | "sign_in" | "address";
  /** The address kept for Ollama. An address is not secret; absent shows the default. */
  address?: string;
};

/** The address Ollama listens on by default. */
export const DEFAULT_OLLAMA_ADDRESS = "http://localhost:11434";

/** One model a provider reports (decision 1484: all of them). */
export type AiModel = {
  /** The name the provider knows it by, which an assistant keeps. */
  modelName: string;
  displayName: string;
};

export interface AiProvidersApi {
  list(): Promise<AiProvider[]>;
  /** Every model the provider reports. Rejects with the server's words when it is not set up or cannot be reached. */
  models(providerName: ProviderName): Promise<AiModel[]>;
  /** Keeps the OpenRouter key in the vault (`openrouter_api_key`). */
  saveKey(providerName: ProviderName, key: string): Promise<AiProvider>;
  /** Keeps the address Ollama is reached at on the home network. */
  saveAddress(providerName: ProviderName, address: string): Promise<AiProvider>;
  /** Signs in to a vendor's subscription, Claude or Codex. */
  signIn(providerName: ProviderName): Promise<AiProvider>;
  signOut(providerName: ProviderName): Promise<AiProvider>;
  /** The household's model for background work. Null: none is set. */
  backgroundModel(): Promise<ChosenModel | null>;
  /** Gives back what the server holds. Rejects with the server's words. */
  setBackgroundModel(model: ChosenModel): Promise<ChosenModel | null>;
  /** Uses no model, so no email text goes to an AI. */
  clearBackgroundModel(): Promise<ChosenModel | null>;
}

/** A model of a provider, as the server keeps it. */
export type ChosenModel = {
  providerName: string;
  modelName: string;
};

/** Said wherever no model for background work is set. */
export const NO_BACKGROUND_MODEL = "Not set. No email text goes to an AI.";

/**
 * The providers the server can use for background work. It refuses a model of
 * any other: `is_valid` in `apps/server/src/email/background_model.rs`, through
 * `AiProviders::is_supported`. No message tells the panel, so keep them in step.
 */
const BACKGROUND_WORK_PROVIDERS: readonly ProviderName[] = [
  "openrouter",
  "ollama",
];

/** Said when none of those is set up, also when Claude or Codex is. */
export const NO_BACKGROUND_WORK_PROVIDER =
  "No AI provider for background work is set up. Set up OpenRouter or Ollama first.";

/** Whether the server can send this provider background work now. */
export function canDoBackgroundWork(provider: AiProvider | undefined): boolean {
  return (
    provider !== undefined &&
    BACKGROUND_WORK_PROVIDERS.includes(provider.providerName) &&
    (provider.setUp || !!provider.failing)
  );
}

/** Where the text of new emails goes, with the chosen model's provider. */
export function emailTextLine(title: string, askable: boolean): string {
  return askable
    ? `The text of new emails is sent to ${title}.`
    : `${title} is not set up. No email text goes to an AI.`;
}

/** Providers an assistant can be given: those set up on the server. */
export function usableProviders(providers: readonly AiProvider[]) {
  return providers.filter((provider) => provider.setUp);
}

/** The name and words the admin reads for each provider the server lists. */
const PROVIDER_TEXTS: Record<
  ProviderName,
  { title: string; description: string }
> = {
  claude_code: {
    title: "Claude",
    description: "A Claude subscription, through Claude Code.",
  },
  codex: {
    title: "Codex",
    description: "A ChatGPT subscription, through Codex.",
  },
  openrouter: {
    title: "OpenRouter",
    description: "Many models, paid per use with a key.",
  },
  ollama: {
    title: "Ollama",
    description: "Local and private, on the home network.",
  },
};

const NOT_ON_THE_SERVER = "Not on the server yet.";

/** The AI providers on the real server, through the bridge. */
export function createServerAiProvidersApi(bridge: Bridge): AiProvidersApi {
  const list = async (): Promise<AiProvider[]> => {
    const answer = await ask(
      bridge,
      "ai_providers.list",
      {},
      "ai_providers.listed",
    );
    return answer.providers.map((one) => {
      const name = one.provider_name as ProviderName;
      const texts = PROVIDER_TEXTS[name];
      return {
        providerName: name,
        title: texts?.title ?? one.provider_name,
        description: texts?.description ?? "",
        setUp: one.state === "ready",
        failing: one.state === "failing",
        setUpWith: one.needs_key
          ? "key"
          : name === "claude_code" || name === "codex"
            ? "sign_in"
            : "address",
      };
    });
  };
  const found = async (providerName: ProviderName) => {
    const provider = (await list()).find(
      (one) => one.providerName === providerName,
    );
    if (!provider) throw new Error(`No provider ${providerName}`);
    return provider;
  };
  return {
    list,
    async models(providerName) {
      const answer = await ask(
        bridge,
        "ai_providers.list_models",
        { provider_name: providerName },
        "ai_providers.models_listed",
      );
      return answer.models.map((one) => ({
        modelName: one.model_name,
        displayName: one.display_name,
      }));
    },
    async saveKey(providerName, key) {
      await ask(
        bridge,
        "vault.set",
        { secret_name: "openrouter_api_key", secret_value: key },
        "vault.saved",
      );
      return found(providerName);
    },
    // Gaps: the server has no message for an address or a vendor sign-in yet.
    saveAddress: async () => {
      throw new Error(NOT_ON_THE_SERVER);
    },
    signIn: async () => {
      throw new Error(NOT_ON_THE_SERVER);
    },
    signOut: async () => {
      throw new Error(NOT_ON_THE_SERVER);
    },
    async backgroundModel() {
      const answer = await ask(
        bridge,
        "background_model.get",
        {},
        "background_model",
      );
      return chosenModel(answer);
    },
    async setBackgroundModel({ providerName, modelName }) {
      const answer = await ask(
        bridge,
        "background_model.set",
        { model: { provider_name: providerName, model_name: modelName } },
        "background_model",
      );
      return chosenModel(answer);
    },
    async clearBackgroundModel() {
      const answer = await ask(
        bridge,
        "background_model.clear",
        {},
        "background_model",
      );
      return chosenModel(answer);
    },
  };
}

function chosenModel({ model }: BackgroundModelState): ChosenModel | null {
  return model === null
    ? null
    : { providerName: model.provider_name, modelName: model.model_name };
}

/** The models of each provider in the fake. */
const FAKE_MODELS: Partial<Record<ProviderName, readonly string[]>> = {
  openrouter: [
    "openai/gpt-4o-mini",
    "anthropic/claude-haiku-4.5",
    "google/gemini-2.5-flash",
    "mistralai/mistral-small-3.2",
  ],
  ollama: ["llama3.2", "qwen3:8b", "mistral-nemo", "gemma3:12b"],
  claude_code: ["sonnet", "opus", "haiku"],
  codex: ["gpt-6.2-sol", "gpt-6.2-astra", "gpt-6.1-terra", "gpt-6-luna"],
};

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
  let background: ChosenModel | null = null;
  return {
    list: async () => providers.map((provider) => ({ ...provider })),
    backgroundModel: async () => background,
    async setBackgroundModel(model) {
      background = { ...model };
      return background;
    },
    async clearBackgroundModel() {
      background = null;
      return background;
    },
    async models(providerName) {
      if (!find(providerName).setUp) {
        throw new Error("The server could not do that now. Not set up.");
      }
      return (FAKE_MODELS[providerName] ?? []).map((modelName) => ({
        modelName,
        displayName: modelName,
      }));
    },
    async saveKey(providerName, key) {
      const provider = find(providerName);
      provider.setUp = key.trim() !== "";
      return { ...provider };
    },
    async saveAddress(providerName, address) {
      const provider = find(providerName);
      provider.setUp = address.trim() !== "";
      provider.address = address.trim() === "" ? undefined : address.trim();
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
