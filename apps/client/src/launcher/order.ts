/** What the ordering needs of an action. */
export type Orderable = {
  name: string;
  title: string;
  keywords: string[];
};

function wordStarts(text: string, query: string): boolean {
  return text
    .toLowerCase()
    .split(/[^\p{L}\p{N}]+/u)
    .some((word) => word.startsWith(query));
}

// 0: a word of the title starts with the words typed; 1: a word of a keyword
// does; 2: the words are somewhere inside; undefined: no match.
function matchRank(action: Orderable, query: string): number | undefined {
  if (wordStarts(action.title, query)) return 0;
  if (action.keywords.some((keyword) => wordStarts(keyword, query))) return 1;
  const inside = [action.title, ...action.keywords].some((text) =>
    text.toLowerCase().includes(query),
  );
  return inside ? 2 : undefined;
}

/**
 * The actions in the order the launcher lists them. Without words: by use
 * (`scores`, higher first), equal use in the registry's order. With words:
 * only the actions whose title or keywords hold them, word starts first, then
 * by use.
 */
export function orderActions<T extends Orderable>(
  actions: readonly T[],
  scores: ReadonlyMap<string, number>,
  query: string,
): T[] {
  const words = query.trim().toLowerCase();
  const ranked = actions
    .map((action, place) => ({
      action,
      place,
      rank: words === "" ? 0 : matchRank(action, words),
      score: scores.get(action.name) ?? 0,
    }))
    .filter((entry) => entry.rank !== undefined);
  ranked.sort(
    (first, second) =>
      (first.rank ?? 0) - (second.rank ?? 0) ||
      second.score - first.score ||
      first.place - second.place,
  );
  return ranked.map((entry) => entry.action);
}
