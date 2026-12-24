/// <reference types="node" />
// The recorded media player card of scripts/stub-openrouter.ts, on its own so
// it is easy to change with the schema of `MediaPlayer`:
//
//   MediaPlayer(items)
//   item: {source_id, item_id, title, media_kind, artist_name?, duration_seconds?}
//
// `media.find` returns its items in exactly this shape, and the model is told to
// copy them unchanged. The card is made from that result.

/** The A2UI Express text of a player card for the first item found, or null. */
export function mediaPlayerCard(found: {
  items?: Record<string, unknown>[];
}): string | null {
  const first = found.items?.[0];
  if (!first) return null;
  const item = Object.entries(first)
    .map(([name, value]) => `${name}: ${JSON.stringify(value)}`)
    .join(", ");
  return `root = MediaPlayer([{${item}}])\n`;
}
