export type TextPart = { text: string; matched: boolean };

/**
 * Cuts a result's text into the parts that matched the query and the parts
 * that did not. Capitals are ignored. Every match is marked, not only the first.
 */
export function splitMatches(text: string, query: string): TextPart[] {
  const needle = query.trim().toLowerCase();
  if (needle === "") return [{ text, matched: false }];
  const lower = text.toLowerCase();
  // Some letters change length in lower case; then nothing is marked.
  if (lower.length !== text.length) return [{ text, matched: false }];
  const parts: TextPart[] = [];
  let from = 0;
  for (;;) {
    const at = lower.indexOf(needle, from);
    if (at === -1) break;
    if (at > from) parts.push({ text: text.slice(from, at), matched: false });
    parts.push({ text: text.slice(at, at + needle.length), matched: true });
    from = at + needle.length;
  }
  if (from < text.length)
    parts.push({ text: text.slice(from), matched: false });
  return parts;
}
