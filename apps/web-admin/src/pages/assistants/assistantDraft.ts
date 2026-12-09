// The pure part of the assistant page: the draft of a new assistant and the
// changes made to a draft. No React.

import { type AiProvider, usableProviders } from "../ai/api";
import type { NewAssistant } from "./api";

/**
 * A blank assistant. The defaults live here and nowhere else (they are an open
 * question): the first usable provider, English, the butterfly, household scope.
 */
export function newAssistantDraft(providers: AiProvider[]): NewAssistant {
  return {
    assistantName: "",
    wakePhrases: [],
    voice: null,
    language: "en",
    figure: "butterfly",
    personality: "",
    providerName: usableProviders(providers)[0]?.providerName ?? null,
    modelName: "",
    moduleNames: [],
    scope: "household",
  };
}

/** A copy of the draft with the module given or taken away. */
export function withModule<Draft extends NewAssistant>(
  draft: Draft,
  moduleName: string,
  given: boolean,
): Draft {
  const others = draft.moduleNames.filter((name) => name !== moduleName);
  return { ...draft, moduleNames: given ? [...others, moduleName] : others };
}

/** A copy of the draft with the wake phrase added. Blank and repeated phrases are ignored. */
export function withWakePhrase<Draft extends NewAssistant>(
  draft: Draft,
  phrase: string,
): Draft {
  const trimmed = phrase.trim();
  if (trimmed === "" || draft.wakePhrases.includes(trimmed)) return draft;
  return { ...draft, wakePhrases: [...draft.wakePhrases, trimmed] };
}

/** A copy of the draft without the wake phrase. */
export function withoutWakePhrase<Draft extends NewAssistant>(
  draft: Draft,
  phrase: string,
): Draft {
  const trimmed = phrase.trim();
  return {
    ...draft,
    wakePhrases: draft.wakePhrases.filter((one) => one !== trimmed),
  };
}

const sorted = (names: string[]) => [...names].sort().join("\n");

/** True when the draft differs from the saved assistant (the id is not compared). */
export function isDraftChanged(saved: NewAssistant, draft: NewAssistant) {
  return (
    saved.assistantName !== draft.assistantName ||
    saved.wakePhrases.join("\n") !== draft.wakePhrases.join("\n") ||
    saved.voice !== draft.voice ||
    saved.language !== draft.language ||
    saved.figure !== draft.figure ||
    saved.personality !== draft.personality ||
    saved.providerName !== draft.providerName ||
    saved.modelName !== draft.modelName ||
    sorted(saved.moduleNames) !== sorted(draft.moduleNames) ||
    saved.scope !== draft.scope
  );
}

/** What stops the draft from being saved, in words; nothing when it can be saved. */
export function draftProblem(draft: NewAssistant): string | undefined {
  if (draft.assistantName.trim() === "") return "Give the assistant a name.";
  return undefined;
}
