// Writes the catalogue files the server reads, from the schemas in
// `src/a2ui/cards/schemas.ts`. Run: `bun packages/ui/scripts/write-catalogue.ts`

import { mkdirSync, writeFileSync } from "node:fs";
import { catalogueFiles } from "../src/a2ui/cards/schemas";

const folder = new URL(
  "../../../apps/server/src/a2ui/catalogue/",
  import.meta.url,
);

mkdirSync(folder, { recursive: true });
for (const [name, text] of Object.entries(catalogueFiles())) {
  writeFileSync(new URL(name, folder), text);
}
