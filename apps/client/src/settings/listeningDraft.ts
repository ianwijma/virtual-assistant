// The unsaved changes of the listening page, as plain functions.
import type { ListeningApi, ListeningStatus } from "./listening";

/** The changed fields. A field that is absent is not changed. */
export type ListeningDraft = {
  alwaysListeningOn?: boolean;
  pushToTalkKeys?: string[];
};

const sameKeys = (left: string[], right: string[]) =>
  left.length === right.length && left.every((key, at) => key === right[at]);

/** A field set back to its saved value leaves the draft. */
export function normalise(
  draft: ListeningDraft,
  saved: ListeningStatus,
): ListeningDraft {
  const next: ListeningDraft = {};
  if (
    draft.alwaysListeningOn !== undefined &&
    draft.alwaysListeningOn !== saved.alwaysListeningOn
  )
    next.alwaysListeningOn = draft.alwaysListeningOn;
  if (
    draft.pushToTalkKeys !== undefined &&
    !sameKeys(draft.pushToTalkKeys, saved.pushToTalkKeys)
  )
    next.pushToTalkKeys = draft.pushToTalkKeys;
  return next;
}

/** One change for the keys, one for the switch. */
export function listeningChangeCount(draft: ListeningDraft): number {
  return (
    (draft.alwaysListeningOn === undefined ? 0 : 1) +
    (draft.pushToTalkKeys === undefined ? 0 : 1)
  );
}

/** What the page shows: the draft over the saved status. */
export function shownListening(saved: ListeningStatus, draft: ListeningDraft) {
  return {
    alwaysListeningOn: draft.alwaysListeningOn ?? saved.alwaysListeningOn,
    pushToTalkKeys: draft.pushToTalkKeys ?? saved.pushToTalkKeys,
  };
}

/**
 * Saves the switch first, so turning listening off never waits for the keys,
 * then the keys, each on its own. Rejects with the first failure after both
 * were tried; a field that failed stays in the draft at the re-read.
 */
export async function saveListening(
  api: ListeningApi,
  draft: ListeningDraft,
): Promise<void> {
  let failure: unknown = null;
  if (draft.alwaysListeningOn !== undefined) {
    try {
      await api.setAlways(draft.alwaysListeningOn);
    } catch (error) {
      failure = error;
    }
  }
  if (draft.pushToTalkKeys !== undefined) {
    try {
      await api.setKeys(draft.pushToTalkKeys);
    } catch (error) {
      failure ??= error;
    }
  }
  if (failure !== null) throw failure;
}
