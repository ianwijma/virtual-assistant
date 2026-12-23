import { z } from "zod";

// The shape of `licences.json`, written by `cargo run -p xtask -- licences`.
// The names match the generator's file exactly.

/** The groups of the list, in the order they are shown. */
export const licenceEntryGroups = [
  "models_and_voices",
  "fonts",
  "icons_and_sounds",
  "libraries",
] as const;

const licenceEntryGroupSchema = z.enum(licenceEntryGroups);

const licenceTextSchema = z.object({
  /** `MIT`, or `<SPDX>:<crate>` when a crate's own file differs from the SPDX text. */
  licence_text_key: z.string(),
  licence_name: z.string(),
  full_text: z.string(),
});

const licenceEntrySchema = z.object({
  entry_group: licenceEntryGroupSchema,
  entry_name: z.string(),
  entry_version: z.string().nullable(),
  publisher_name: z.string(),
  source_link: z.string(),
  /** An SPDX id such as `MIT`, or `public-domain`. */
  licence_name: z.string(),
  copyright_lines: z.array(z.string()),
  /** Several for `MIT OR Apache-2.0`. */
  licence_text_keys: z.array(z.string()),
  /** Only on a model: the kind as the model catalogue names it, such as `speech_to_text`. */
  model_kind: z.string().optional(),
});

export const licenceListSchema = z.object({
  heem_version: z.string(),
  licence_texts: z.array(licenceTextSchema),
  /** In display order: by group, then by name. */
  licence_entries: z.array(licenceEntrySchema),
});

export type LicenceEntryGroup = z.infer<typeof licenceEntryGroupSchema>;
export type LicenceText = z.infer<typeof licenceTextSchema>;
export type LicenceEntry = z.infer<typeof licenceEntrySchema>;
export type LicenceList = z.infer<typeof licenceListSchema>;

/** The heading of each group. */
export const licenceGroupHeadings: Record<LicenceEntryGroup, string> = {
  models_and_voices: "Models and voices",
  fonts: "Fonts",
  icons_and_sounds: "Icons and sounds",
  libraries: "Libraries",
};

/** A licence as a person reads it: `public-domain` becomes "Public domain". */
export function licenceLabel(licenceName: string): string {
  return licenceName === "public-domain" ? "Public domain" : licenceName;
}

const modelKindLabels: Record<string, string> = {
  speech_to_text: "Speech to text",
  speech_gate: "Speech gate",
  voice: "Voice",
  speaker: "Speaker recognition",
};

/** A model kind in plain words. A kind this build does not know is shown as written. */
export function modelKindLabel(modelKind: string): string {
  return modelKindLabels[modelKind] ?? modelKind;
}

/** The entries of one group, in the file's order. */
export function entriesOfGroup(
  list: LicenceList,
  group: LicenceEntryGroup,
): LicenceEntry[] {
  return list.licence_entries.filter((entry) => entry.entry_group === group);
}

/** The full texts an entry points at. A key the list does not hold is left out. */
export function textsOfEntry(
  list: LicenceList,
  entry: LicenceEntry,
): LicenceText[] {
  return entry.licence_text_keys.flatMap((key) => {
    const found = list.licence_texts.find(
      (text) => text.licence_text_key === key,
    );
    return found ? [found] : [];
  });
}
