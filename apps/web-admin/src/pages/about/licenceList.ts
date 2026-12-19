import { type LicenceList, licenceListSchema } from "@heem/ui";

/**
 * The generated licence list, `licences.json` in the built panel's own
 * folder (made by `just licences`, which the production build runs first).
 *
 * The dev server and the tests (`import.meta.env.DEV`) fall back to the small
 * fixture of `@heem/ui` when the file is not there. A production build has no
 * fallback: `vite.config.ts` stops it without the file, and a file that
 * cannot be read here gives `null`, so the screen says the list is missing.
 */
export async function loadLicenceList(
  fetchFile: typeof fetch = fetch,
): Promise<LicenceList | null> {
  try {
    const response = await fetchFile(
      `${import.meta.env.BASE_URL}licences.json`,
    );
    // The dev server answers a missing file with the page itself: not JSON.
    return licenceListSchema.parse(await response.json());
  } catch {
    if (!import.meta.env.DEV) return null;
    const fixture = await import("@heem/ui/licences.fixture.json");
    return licenceListSchema.parse(fixture.default);
  }
}
