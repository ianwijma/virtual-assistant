/**
 * How a caller says who waits for what it asks the server, for the web admin's
 * wait line. It holds for the requests made during the call itself, so not for
 * one that comes after an `await`.
 */
export type Asking = {
  /** The panel asks by itself: nobody waits for the answer. */
  background: boolean;
  /** Ends the wait of each request made during the call. */
  ends: (() => void)[];
};

let asking: Asking | undefined;

/** What the caller said, while it asks. */
export const currentAsking = () => asking;

function askAs<T>(how: Asking, ask: () => T): T {
  const before = asking;
  asking = how;
  try {
    return ask();
  } finally {
    asking = before;
  }
}

/** Ask what nobody waits for, such as a list that is read again on a timer. */
export function askInBackground<T>(ask: () => T): T {
  return askAs({ background: true, ends: asking?.ends ?? [] }, ask);
}

/**
 * Ask what the caller may give up on before the answer comes. `giveUp` ends
 * the wait: the page no longer expects the answer.
 */
export function askWithLimit<T>(ask: () => T): {
  answer: T;
  giveUp: () => void;
} {
  const ends: (() => void)[] = [];
  const answer = askAs({ background: asking?.background ?? false, ends }, ask);
  return {
    answer,
    giveUp: () => {
      for (const end of ends) end();
    },
  };
}
