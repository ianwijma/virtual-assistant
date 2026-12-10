/** What the open sheet holds while the admin types and sends. */
export type Draft = {
  typedName: string;
  typedValue: string;
  waiting: boolean;
  problem: string;
};

export const emptyDraft: Draft = {
  typedName: "",
  typedValue: "",
  waiting: false,
  problem: "",
};

/**
 * Sending: the draft comes back with no value in it. The value is returned
 * on its own, to go to the request and nowhere else.
 */
export function submit(draft: Draft): { draft: Draft; secretValue: string } {
  return {
    draft: { ...draft, typedValue: "", waiting: true, problem: "" },
    secretValue: draft.typedValue,
  };
}

/** A request failed: show the line, keep no value. The admin types it again. */
export function failed(draft: Draft, problem: string): Draft {
  return { ...draft, typedValue: "", waiting: false, problem };
}
