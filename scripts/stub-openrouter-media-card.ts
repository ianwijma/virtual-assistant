/// <reference types="node" />
// The recorded media player card of scripts/stub-openrouter.ts, on its own so
// it is easy to change: the schema of `MediaPlayer` comes with the card itself
// (spec "Cards an assistant composes", PR 9). This is the shape the spec names:
//
//   MediaPlayer(source_id, items)
//   item: {item_id, title, artist_name?, duration_seconds?, media_kind}
//
// A model copies the values from what `media.find` found, so the card is made
// from that result.

type FoundItem = {
  source_id: string;
  item_id: string;
  title: string;
  artist_name?: string | null;
  duration_seconds?: number | null;
};

/** The A2UI Express text of a player card for the first track found, or null. */
export function mediaPlayerCard(found: { items?: FoundItem[] }): string | null {
  const track = found.items?.[0];
  if (!track) return null;
  const fields: [string, unknown][] = [
    ["item_id", track.item_id],
    ["title", track.title],
    ["artist_name", track.artist_name],
    ["duration_seconds", track.duration_seconds],
    ["media_kind", "audio"],
  ];
  const item = fields
    .filter(([, value]) => value !== null && value !== undefined)
    .map(([name, value]) => `${name}: ${JSON.stringify(value)}`)
    .join(", ");
  return `root = MediaPlayer(${JSON.stringify(track.source_id)}, [{${item}}])\n`;
}
