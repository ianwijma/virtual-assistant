// A fake of the assistant's character record, stored by Assistant voice and
// character; replaced when that package is merged.
//
// The types mirror `CharacterRecord` and `FigureReference` in
// crates/figure/src/drive/character.rs (snake_case JSON). The version is the
// manifest's; the hash is the real sha256 of the committed package zip.

/** Which figure an assistant has, and the person's option choices. */
export interface FigureReference {
  id: string;
  version: string;
  hash: string;
  /** Option name to choice name, such as `colour` to `gold`. */
  options: Record<string, string>;
}

/** The character of one assistant. An assistant may have no figure. */
export interface CharacterRecord {
  figure: FigureReference | null;
}

/** The default assistant: "Heem", with the butterfly (assistants.md). */
export const DEFAULT_ASSISTANT_NAME = "Heem";

export const fakeCharacterStore: Record<string, CharacterRecord> = {
  [DEFAULT_ASSISTANT_NAME]: {
    figure: {
      id: "butterfly",
      version: "0.2.0",
      hash: "da13c7d027a038d792972cf0df7fd4311558c9915ee904f85f14ad297d43e14d",
      options: {},
    },
  },
  "Axolotl helper": {
    figure: {
      id: "axolotl",
      version: "0.2.0",
      hash: "8b7535cd45e5f6e7baa09545b02b0f8b540cdf193b0dee9d72b8ffde9316999d",
      // The axolotl's first colour is pink: gold is not the default.
      options: { colour: "gold" },
    },
  },
  "Quiet helper": { figure: null },
};

/** The record of an assistant by name, or `undefined` when there is none. */
export function fakeCharacterRecord(
  assistantName: string,
): CharacterRecord | undefined {
  return fakeCharacterStore[assistantName];
}
