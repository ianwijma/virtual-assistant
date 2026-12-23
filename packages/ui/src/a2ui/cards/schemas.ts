// The components an assistant may use on a composed card, and the two
// catalogue files the server reads (see docs/design/technical/a2ui.md).
// `scripts/write-catalogue.ts` writes the files from here.

import { basicCatalog, TextApi } from "@a2ui/web_core/catalogs/basic/v1";
import {
  Catalog,
  CommonSchemas,
  type ComponentApi,
  spec,
} from "@a2ui/web_core/v1_0";
import { z } from "zod";

/** The id of our catalogue for composed cards. */
export const cardsCatalogId = "heem.local:cards/1";

const { DynamicString, DynamicBoolean } = CommonSchemas;

// The model reads every description. `REF:` makes the file refer to the
// common type, as A2UI's own basic catalogue does.
function text(description: string) {
  return DynamicString.describe(`REF:#/$defs/DynamicString|${description}`);
}

function flag(description: string) {
  return DynamicBoolean.describe(`REF:#/$defs/DynamicBoolean|${description}`);
}

function options() {
  return z
    .array(
      spec(
        z.object({
          label: text("The words shown for this choice."),
          value: z
            .string()
            .describe("What is sent when this choice is the chosen one."),
        }),
        { closure: "additionalProperties" },
      ),
    )
    .describe("The choices.");
}

function component(
  name: string,
  description: string,
  properties: z.ZodRawShape,
): ComponentApi {
  return {
    name,
    schema: spec(z.object(properties).describe(description).strict(), {
      mixins: [],
    }),
  };
}

// Written out, not bound: the app starts the music from the card as it arrives.
// The tool `media.find` returns its items in exactly this shape
// (crates/modules/src/media/mod.rs).
function playerItems() {
  return z
    .array(
      spec(
        z.object({
          source_id: z.string().describe("The media source it comes from."),
          item_id: z.string().describe("The item's id in that source."),
          title: z.string().describe("The title."),
          media_kind: z
            .enum(["audio", "video"])
            .describe("Whether it is music or a video."),
          artist_name: z
            .string()
            .describe("The artist, or the channel of a video.")
            .optional(),
          album_name: z
            .string()
            .describe("The album a track is on.")
            .optional(),
          duration_seconds: z
            .number()
            .describe("How long it plays, in seconds.")
            .optional(),
        }),
        { closure: "additionalProperties" },
      ),
    )
    .min(1)
    .refine(
      (items) =>
        items.length === 1 ||
        items.every((item) => item.media_kind === "audio"),
      "A video stands alone.",
    )
    .describe(
      "The tracks, played one after another, or exactly one video and nothing else.",
    );
}

// The rule of `playerItems` that Zod cannot write into a file: a list that is
// not all music holds one item.
const videoStandsAlone = {
  if: {
    not: { items: { properties: { media_kind: { const: "audio" } } } },
  },
  // biome-ignore lint/suspicious/noThenProperty: a keyword of JSON Schema
  then: { maxItems: 1 },
};

const chosen = "The value of the chosen option. Bind it to the data model.";
const timerId = "The `id` a timer tool gave. Never make one up.";
const listId = "The `list_id` a list tool gave. Never make one up.";

/** Our components: the base ones A2UI's basic catalogue lacks. */
export const cardComponents: ComponentApi[] = [
  component("Label", "A small caption over a group or a control.", {
    text: text("The words of the label."),
  }),
  component("Select", "A field that opens a list to choose one option from.", {
    label: text("What the select is for."),
    options: options(),
    value: text(chosen),
  }),
  component("Toggle", "A switch that turns one thing on or off.", {
    label: text("What the switch turns on or off."),
    value: flag("Whether it is on. Bind it to the data model."),
  }),
  component(
    "Segmented",
    "Two to four short options side by side, one of them chosen.",
    {
      label: text("What the choice is about."),
      options: options(),
      value: text(chosen),
    },
  ),
  component("RadioChoices", "A list of choices, exactly one of them chosen.", {
    label: text("What the choice is about."),
    options: options(),
    value: text(chosen),
  }),
  // The household's own cards: the model gives the id, the device draws the
  // real timer or list.
  component(
    "TimerCard",
    "A running or paused timer of the household, counting down, with its buttons.",
    { timer_id: text(timerId) },
  ),
  component(
    "AlarmCard",
    "An alarm of the household, with its on and off switch.",
    { timer_id: text(timerId) },
  ),
  component("ReminderCard", "A reminder of the household.", {
    timer_id: text(timerId),
  }),
  component(
    "Checklist",
    "A checklist of the household, which the person can tick and change.",
    { list_id: text(listId) },
  ),
  component(
    "Note",
    "A note of the household, which the person can read and edit.",
    { list_id: text(listId) },
  ),
  component(
    "MediaPlayer",
    "Plays music or a video, and starts by itself. Give it the items that media.find returned, unchanged and in their order. Of videos, give only the one that fits best: a card plays one video.",
    { items: playerItems() },
  ),
];

const cardsCatalog = new Catalog(cardsCatalogId, "1.0", cardComponents, []);

// A card shows words as plain characters, so the model must not read that
// Markdown works. Only this description differs from A2UI's own.
const plainTextApi: ComponentApi = {
  name: TextApi.name,
  schema: spec(
    TextApi.schema.extend({
      text: text(
        "The words to show. They show exactly as written, as plain characters: Markdown and HTML do not work.",
      ),
    }),
    { mixins: [] },
  ),
};

/** The components of A2UI's basic catalogue, as a composed card has them. */
export const basicComponentApis: ComponentApi[] = [
  ...basicCatalog.components.values(),
].map((api) => (api.name === TextApi.name ? plainTextApi : api));

type ObjectSchema = {
  properties?: Record<string, unknown>;
  required?: string[];
  allOf?: ObjectSchema[];
};

type CatalogueJson = {
  components?: Record<string, ObjectSchema>;
  functions?: Record<string, ObjectSchema>;
};

// Express takes positional arguments in the order of the properties, so the
// required ones go first. Each group keeps its order.
function requiredFirst(schema: ObjectSchema) {
  if (!schema.properties) return;
  const required = new Set(schema.required);
  schema.properties = Object.fromEntries(
    Object.entries(schema.properties).sort(
      ([a], [b]) => Number(required.has(b)) - Number(required.has(a)),
    ),
  );
}

// A schema and the parts it is made of.
function parts(schema: ObjectSchema): ObjectSchema[] {
  return [schema, ...(schema.allOf ?? [])];
}

/** A catalogue as the text of its file. */
export function fileText(catalog: { toJson(): unknown }): string {
  // A copy, so that the catalogue the screens use stays as it is.
  const json: CatalogueJson = JSON.parse(JSON.stringify(catalog.toJson()));
  for (const schema of Object.values(json.components ?? {})) {
    parts(schema).forEach(requiredFirst);
  }
  const player = json.components?.MediaPlayer?.properties;
  if (player) player.items = { ...(player.items ?? {}), ...videoStandsAlone };
  for (const schema of Object.values(json.functions ?? {})) {
    for (const part of parts(schema)) {
      const args = part.properties?.args as ObjectSchema | undefined;
      if (args) requiredFirst(args);
    }
  }
  return `${JSON.stringify(json, null, 2)}\n`;
}

/** What each catalogue file holds, by file name. */
export function catalogueFiles() {
  return {
    "basic.json": fileText(
      basicCatalog.copyWith<ComponentApi>({ components: basicComponentApis }),
    ),
    "cards.json": fileText(cardsCatalog),
  };
}
