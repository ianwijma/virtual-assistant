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
