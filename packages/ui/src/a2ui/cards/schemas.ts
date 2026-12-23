// The components an assistant may use on a composed card, and the two
// catalogue files the server reads (see docs/design/technical/a2ui.md).
// `scripts/write-catalogue.ts` writes the files from here.

import { basicCatalog } from "@a2ui/web_core/catalogs/basic/v1";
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

// The order of the properties is the order of the arguments in Express, so
// the required ones come first.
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

const chosen = "The value of the chosen option. Bind it to the data model.";

/** Our components: the base ones A2UI's basic catalogue lacks. */
const cardComponents: ComponentApi[] = [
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
];

const cardsCatalog = new Catalog(cardsCatalogId, "1.0", cardComponents, []);

function fileText(catalog: { toJson(): unknown }): string {
  return `${JSON.stringify(catalog.toJson(), null, 2)}\n`;
}

/** What each catalogue file holds, by file name. */
export function catalogueFiles() {
  return {
    "basic.json": fileText(basicCatalog),
    "cards.json": fileText(cardsCatalog),
  };
}
