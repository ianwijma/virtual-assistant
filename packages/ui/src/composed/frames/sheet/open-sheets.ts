import { useSyncExternalStore } from "react";

/** A sheet that is open now, as the rest of the page sees it. */
export type OpenSheet = {
  /** Goes on at once, or after the question when something is not saved. */
  leave: (go: () => void) => void;
  /** Closes without a question: what was typed goes. */
  drop: () => void;
  /** It holds input that is not saved. */
  isUnsaved: () => boolean;
};

// The sheets that are open, the newest last.
const openSheets: OpenSheet[] = [];
const listeners = new Set<() => void>();

function tell() {
  for (const listener of listeners) listener();
}

/** Gives back how to take it out again. */
export function addOpenSheet(sheet: OpenSheet): () => void {
  openSheets.push(sheet);
  tell();
  return () => {
    openSheets.splice(openSheets.indexOf(sheet), 1);
    tell();
  };
}

/**
 * For every way to another screen that a person can take while a sheet is
 * open. `go` runs at once, or after Save or Discard when a sheet holds input
 * that is not saved. With Stay it does not run.
 */
export function leaveSheets(go: () => void): void {
  const left = [...openSheets];
  const next = () => {
    const sheet = left.pop();
    if (sheet) sheet.leave(next);
    else go();
  };
  next();
}

/**
 * Closes every open sheet without a question, with what was typed in it: the
 * person whose words they are is signed out.
 */
export function dropSheets(): void {
  for (const sheet of [...openSheets].reverse()) sheet.drop();
}

/**
 * Whether an open sheet holds input that is not saved. For what changes the
 * screen when nobody is there to answer a question.
 */
export function sheetsHoldInput(): boolean {
  return openSheets.some((sheet) => sheet.isUnsaved());
}

/** Whether a sheet is open, anywhere on the page. */
export function useSheetIsOpen(): boolean {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    () => openSheets.length > 0,
    () => false,
  );
}
