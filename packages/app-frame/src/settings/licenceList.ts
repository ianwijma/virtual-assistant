import { type LicenceList, licenceListSchema } from "@heem/ui";

/**
 * The licence list for the About page. The production build ships the
 * generated `licences.json` (the client's build stops without it: see its
 * vite.config.ts), which is fetched when About opens, not bundled. The dev server, the tests
 * and Storybook always use the fixture of @heem/ui instead, also when a
 * generated `public/licences.json` happens to exist.
 */
export async function loadLicenceList(): Promise<LicenceList> {
  if (import.meta.env.PROD) {
    const response = await fetch(`${import.meta.env.BASE_URL}licences.json`);
    if (!response.ok) throw new Error(`licences.json: ${response.status}`);
    return licenceListSchema.parse(await response.json());
  }
  const fixture = await import("@heem/ui/licences.fixture.json");
  return licenceListSchema.parse(fixture.default);
}
