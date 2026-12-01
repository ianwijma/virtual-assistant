// 100,000 deterministic fake actions, and the filter over them.

export const AREAS = ["Home", "Work", "Media", "Tools"] as const;
export const ROW_COUNT = 100_000;

const VERBS = [
  "Open",
  "Start",
  "Stop",
  "Add",
  "Find",
  "Copy",
  "Paste",
  "Share",
  "Pin",
  "Mute",
  "Play",
  "Pause",
  "Set",
  "Show",
  "Hide",
  "Send",
];
const NOUNS = [
  "timer",
  "note",
  "playlist",
  "calendar",
  "clipboard",
  "reminder",
  "shopping list",
  "window",
  "message",
  "photo",
  "recipe",
  "alarm",
  "contact",
  "download",
  "bookmark",
  "document",
  "scene",
  "speaker",
];
const ICONS = [
  "Timer",
  "Note",
  "MusicNotes",
  "CalendarBlank",
  "Clipboard",
  "Bell",
  "ListChecks",
  "AppWindow",
  "ChatCircle",
  "Image",
  "ForkKnife",
  "Alarm",
  "User",
  "DownloadSimple",
  "BookmarkSimple",
  "FileText",
  "Lightbulb",
  "SpeakerHigh",
] as const;
export type IconName = (typeof ICONS)[number];

export interface Row {
  title: string;
  sub: string;
  icon: IconName;
  area: number;
  key: string;
}

export interface Rows {
  count: number;
  get(i: number): Row;
  /** Lowercased "title sub" per row, for the filter. */
  hay: string[];
  area: Uint8Array;
}

export function makeRows(count = ROW_COUNT): Rows {
  const hay: string[] = new Array(count);
  const area = new Uint8Array(count);
  const make = (i: number): Row => {
    const noun = NOUNS[(i * 7 + (i >> 4)) % NOUNS.length];
    const a = i % AREAS.length;
    return {
      title: `${VERBS[i % VERBS.length]} ${noun}${i >= 288 ? ` ${i}` : ""}`,
      sub: `${AREAS[a]} · ${i % 3 === 0 ? "Action" : i % 3 === 1 ? "View" : "Application"}`,
      icon: ICONS[(i * 5 + (i >> 3)) % ICONS.length],
      area: a,
      key: i % 4 === 0 ? `Ctrl ${String.fromCharCode(65 + (i % 26))}` : "",
    };
  };
  for (let i = 0; i < count; i++) {
    const r = make(i);
    hay[i] = `${r.title} ${r.sub}`.toLowerCase();
    area[i] = r.area;
  }
  return { count, get: make, hay, area };
}

/** Is `q` a subsequence of `s`? The loose second pass of the filter. */
function subsequence(s: string, q: string): boolean {
  let j = 0;
  for (let i = 0; i < s.length && j < q.length; i++) {
    if (s.charCodeAt(i) === q.charCodeAt(j)) j++;
  }
  return j === q.length;
}

/**
 * Indices of the rows that match, in the original order. Every word must
 * appear as a substring; with no hit at all and 3+ letters, it falls back to
 * a letters-in-order match. `area` -1 means All.
 */
export function filterRows(rows: Rows, query: string, area: number) {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const out = new Int32Array(rows.count);
  let n = 0;
  const pass = (loose: boolean) => {
    n = 0;
    const joined = words.join("");
    for (let i = 0; i < rows.count; i++) {
      if (area >= 0 && rows.area[i] !== area) continue;
      const h = rows.hay[i];
      let ok = true;
      if (loose) ok = subsequence(h, joined);
      else
        for (let w = 0; w < words.length; w++) {
          if (h.indexOf(words[w]) < 0) {
            ok = false;
            break;
          }
        }
      if (ok) out[n++] = i;
    }
  };
  pass(false);
  if (n === 0 && joinedLength(words) >= 3) pass(true);
  return out.subarray(0, n);
}

function joinedLength(words: string[]) {
  return words.reduce((s, w) => s + w.length, 0);
}
