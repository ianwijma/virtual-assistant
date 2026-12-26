import type { SpeechClause } from "@heem/bridge";
import type { CallCaptions } from "@heem/ui";

/** The most characters the line shows: about four rows of 320 wide. */
export const captionLimit = 140;

/** A clause that ends its sentence, also with a quote or bracket after it. */
const endsSentence = /[.!?…。！？؟]["'”’»)\]」』）]*$/u;

/**
 * The captions while the clause at `heard` sounds: that clause, after the
 * clauses of the same sentence before it, as far back as they fit.
 */
export function captionWords(
  clauses: readonly SpeechClause[],
  heard: number,
): CallCaptions | undefined {
  const now = clauses[heard]?.clause_text;
  if (now === undefined) return undefined;
  let said = "";
  for (let before = heard - 1; before >= 0; before--) {
    const words = clauses[before]?.clause_text ?? "";
    if (endsSentence.test(words)) break;
    if ([...words, ...said, ...now].length > captionLimit) break;
    said = said ? `${words} ${said}` : words;
  }
  return said ? { said, now } : { now };
}
