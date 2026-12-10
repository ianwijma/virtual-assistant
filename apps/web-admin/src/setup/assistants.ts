// The assistant interface is not in the protocol yet. This is its shape, as the
// server's `make_default_assistant` takes it (apps/server/src/setup).

/** Placeholder: the default assistant's name is an open question. */
export const DEFAULT_ASSISTANT_NAME = "Heem";

/** What the person chose in the set-up. Mirror of the Rust `DefaultAssistantChoice`. */
export type DefaultAssistantChoice = {
  assistantName: string;
  language: string;
  providerName: string;
  modelName: string;
};

/** The household assistant that was made, with what it was given. */
export type MadeAssistant = DefaultAssistantChoice & {
  figure: "butterfly";
  servesGuests: true;
  everyModule: true;
  everyDevice: true;
};

export interface AssistantInterface {
  makeDefaultAssistant(choice: DefaultAssistantChoice): Promise<MadeAssistant>;
}

/**
 * The interface the panel uses: the fake in the dev server and tests. The
 * built panel saves with `setup.ai_provider`, and the server makes the
 * default assistant then, so this one is never called.
 */
export function createAssistantInterface(): AssistantInterface {
  if (import.meta.env.DEV) return createFakeAssistantInterface();
  return {
    makeDefaultAssistant: () =>
      Promise.reject(
        new Error(
          "The server makes the default assistant when it saves the AI provider.",
        ),
      ),
  };
}

/** A fake that makes the assistant in memory, and lets a test read what it made. */
export function createFakeAssistantInterface(): AssistantInterface & {
  made(): readonly MadeAssistant[];
} {
  const madeAssistants: MadeAssistant[] = [];
  return {
    async makeDefaultAssistant(choice) {
      // One default assistant: a second save updates it with the latest choice.
      const existing = madeAssistants[0];
      if (existing) {
        Object.assign(existing, choice);
        return existing;
      }
      const assistant: MadeAssistant = {
        ...choice,
        figure: "butterfly",
        servesGuests: true,
        everyModule: true,
        everyDevice: true,
      };
      madeAssistants.push(assistant);
      return assistant;
    },
    made: () => madeAssistants,
  };
}
