// The pure part of the assistant page: the draft of a new assistant and the
// changes made to a draft. No React.

import type { ElevenLabsVoice } from "@heem/bridge";
import { type AiProvider, usableProviders } from "../ai/api";
import { type NewAssistant, sameDevices, sameOwner } from "./api";

/**
 * A blank assistant. The defaults live here and nowhere else (decision 1472): the first usable provider, English, the butterfly, the household's, on all devices.
 */
export function newAssistantDraft(providers: AiProvider[]): NewAssistant {
  return {
    assistantName: "",
    wakePhrases: [],
    otherSpellings: {},
    voice: null,
    language: "en",
    figure: "butterfly",
    figureChoices: {},
    personality: "",
    wayOfTalking: "",
    providerName: usableProviders(providers)[0]?.providerName ?? null,
    modelName: "",
    moduleNames: [],
    owner: { kind: "household" },
    devices: { kind: "all" },
    strictnessPercent: null,
    elevenLabsVoice: null,
  };
}

/** The ends and the default of the server's `strictness_percent`. */
export const STRICTNESS = { lowest: 40, highest: 100, usual: 60 } as const;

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
  const { [trimmed]: _, ...otherSpellings } = draft.otherSpellings;
  return {
    ...draft,
    wakePhrases: draft.wakePhrases.filter((one) => one !== trimmed),
    otherSpellings,
  };
}

/** A copy of the draft in which a wake phrase has one more spelling. */
export function withSpelling<Draft extends NewAssistant>(
  draft: Draft,
  phrase: string,
  spelling: string,
): Draft {
  const others = draft.otherSpellings[phrase] ?? [];
  if (others.includes(spelling)) return draft;
  return {
    ...draft,
    otherSpellings: {
      ...draft.otherSpellings,
      [phrase]: [...others, spelling],
    },
  };
}

/** A copy of the draft in which a wake phrase has that spelling no more. */
export function withoutSpelling<Draft extends NewAssistant>(
  draft: Draft,
  phrase: string,
  spelling: string,
): Draft {
  const others = draft.otherSpellings[phrase] ?? [];
  return {
    ...draft,
    otherSpellings: {
      ...draft.otherSpellings,
      [phrase]: others.filter((one) => one !== spelling),
    },
  };
}

/** Every wake phrase with its spellings, as one text to compare. */
const allSpellings = (draft: NewAssistant) =>
  draft.wakePhrases
    .map((one) => [one, ...(draft.otherSpellings[one] ?? [])].join("\t"))
    .join("\n");

const sameElevenLabsVoice = (
  one: ElevenLabsVoice | null,
  other: ElevenLabsVoice | null,
) =>
  one?.model_name === other?.model_name &&
  one?.stability_percent === other?.stability_percent &&
  one?.similarity_percent === other?.similarity_percent;

const sorted = (names: string[]) => [...names].sort().join("\n");

/** True when the draft differs from the saved assistant (the id is not compared). */
export function isDraftChanged(saved: NewAssistant, draft: NewAssistant) {
  return (
    saved.assistantName !== draft.assistantName ||
    allSpellings(saved) !== allSpellings(draft) ||
    saved.voice !== draft.voice ||
    saved.language !== draft.language ||
    saved.figure !== draft.figure ||
    sorted(Object.entries(saved.figureChoices).map(String)) !==
      sorted(Object.entries(draft.figureChoices).map(String)) ||
    saved.personality !== draft.personality ||
    saved.wayOfTalking !== draft.wayOfTalking ||
    saved.providerName !== draft.providerName ||
    saved.modelName !== draft.modelName ||
    saved.strictnessPercent !== draft.strictnessPercent ||
    !sameElevenLabsVoice(saved.elevenLabsVoice, draft.elevenLabsVoice) ||
    sorted(saved.moduleNames) !== sorted(draft.moduleNames) ||
    !sameOwner(saved.owner, draft.owner) ||
    !sameDevices(saved.devices, draft.devices)
  );
}

/**
 * What stops the draft from being saved, in words; nothing when it can be
 * saved. With the saved assistant, a changed provider needs a model of its own.
 */
export function draftProblem(
  draft: NewAssistant,
  saved?: NewAssistant,
): string | undefined {
  if (draft.assistantName.trim() === "") return "Give the assistant a name.";
  // A provider change clears the model, also when the provider ends back on
  // the saved one (A to B to A): an empty model waits for a pick either way.
  if (
    saved &&
    draft.modelName.trim() === "" &&
    (draft.providerName !== saved.providerName || saved.modelName.trim() !== "")
  ) {
    return "Choose a model of the new provider.";
  }
  return undefined;
}
