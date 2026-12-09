// The assistants interface is not in the protocol yet. Wake phrases, voice and
// character are stored with the assistant (Assistant voice and character);
// until that is merged the pages use this fake.

import type { ProviderName } from "../ai/api";

/** A module an assistant can be given. A module is given whole. */
export type AssistantModule = {
  moduleName: string;
  title: string;
  description: string;
};

/** One assistant: identity, brain, abilities and scope. */
export type Assistant = {
  assistantId: string;
  // Identity
  assistantName: string;
  wakePhrases: string[];
  /** A voice of the household's text-to-speech; `null` uses the household voice. */
  voice: string | null;
  language: string;
  figure: string;
  personality: string;
  // Brain
  providerName: ProviderName | null;
  /** Empty until the provider's default is settled. */
  modelName: string;
  // Abilities
  moduleNames: string[];
  // Scope
  scope: "household" | "personal";
};

/** What is sent to add an assistant: everything but its id. */
export type NewAssistant = Omit<Assistant, "assistantId">;

export interface AssistantsApi {
  list(): Promise<Assistant[]>;
  modules(): Promise<AssistantModule[]>;
  add(assistant: NewAssistant): Promise<Assistant>;
  update(assistant: Assistant): Promise<Assistant>;
  /** Refuses to remove the last remaining assistant. */
  remove(assistantId: string): Promise<void>;
}

export const LAST_ASSISTANT =
  "The last remaining assistant cannot be removed.";

const MODULES: AssistantModule[] = [
  {
    moduleName: "notifications",
    title: "Notifications",
    description: "Sends and reads notifications.",
  },
  {
    moduleName: "timers",
    title: "Timers",
    description: "Sets and stops timers.",
  },
  {
    moduleName: "lists",
    title: "Lists",
    description: "Keeps shopping and to-do lists.",
  },
  {
    moduleName: "email",
    title: "Email",
    description: "Reads and drafts email.",
  },
  {
    moduleName: "clipboard",
    title: "Clipboard",
    description: "Moves text between devices.",
  },
];

/** A fake that keeps the assistants in memory, starting with the default "Heem". */
export function createFakeAssistantsApi(): AssistantsApi {
  let nextId = 2;
  const assistants: Assistant[] = [
    {
      assistantId: "assistant-1",
      assistantName: "Heem",
      wakePhrases: ["Hey Heem"],
      voice: null,
      language: "en",
      figure: "butterfly",
      personality: "",
      providerName: "openrouter",
      modelName: "",
      moduleNames: MODULES.map((module) => module.moduleName),
      scope: "household",
    },
  ];
  const copy = (assistant: Assistant): Assistant => ({
    ...assistant,
    wakePhrases: [...assistant.wakePhrases],
    moduleNames: [...assistant.moduleNames],
  });
  return {
    list: async () => assistants.map(copy),
    modules: async () => MODULES.map((module) => ({ ...module })),
    async add(assistant) {
      const added = copy({ ...assistant, assistantId: `assistant-${nextId}` });
      nextId += 1;
      assistants.push(added);
      return copy(added);
    },
    async update(assistant) {
      const index = assistants.findIndex(
        (one) => one.assistantId === assistant.assistantId,
      );
      if (index < 0) throw new Error(`No assistant ${assistant.assistantId}`);
      assistants[index] = copy(assistant);
      return copy(assistant);
    },
    async remove(assistantId) {
      if (assistants.length <= 1) throw new Error(LAST_ASSISTANT);
      const index = assistants.findIndex(
        (one) => one.assistantId === assistantId,
      );
      if (index >= 0) assistants.splice(index, 1);
    },
  };
}
