/**
 * The words the section itself saw typed, and the confirmation they were
 * typed for. Only these may make a danger button work.
 */
export type TypedClaim = { key: string | null; text: string };

/**
 * What an open confirmation answers to: the action and its word. Another
 * action, or a new word for the same action, needs fresh typing. Once the
 * action is done there is no confirmation, so the words typed for it are
 * gone when it can be used again.
 */
export function confirmationKey(
  action: { id: string; word: string; status?: string } | undefined,
): string | null {
  return action && action.status !== "done"
    ? JSON.stringify([action.id, action.word])
    : null;
}

/**
 * The words to show in the field and to check: what was typed here for this
 * confirmation, once the owner of the words holds exactly that. Anything else,
 * such as words left over from another action or a parent that has not caught
 * up yet, shows as nothing typed.
 */
export function shownTyped(
  claim: TypedClaim,
  key: string | null,
  typed: string,
): string {
  return key !== null && claim.key === key && claim.text === typed ? typed : "";
}
