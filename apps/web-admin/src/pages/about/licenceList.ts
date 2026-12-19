import { type LicenceList, licenceListSchema } from "@heem/ui";

/**
 * The generated licence list, `licences.json` in the built panel's own
 * folder (made by `just licences`, which the production build runs first).
 *
 * The dev server and the tests (`import.meta.env.DEV`) always use the small
 * fixture of `@heem/ui`, also when a generated file happens to exist. A
 * production build has no fallback: `vite.config.ts` stops it without the
 * file, and a file that cannot be read here gives `null`, so the screen says
 * the list is missing.
 */
export async function loadLicenceList(
  fetchFile: typeof fetch = fetch,
): Promise<LicenceList | null> {
  if (import.meta.env.DEV) {
    const fixture = await import("@heem/ui/licences.fixture.json");
    return licenceListSchema.parse(fixture.default);
  }
  try {
    const response = await fetchFile(
      `${import.meta.env.BASE_URL}licences.json`,
    );
    // The dev server answers a missing file with the page itself: not JSON.
    return licenceListSchema.parse(await response.json());
  } catch {
    return null;
  }
}
