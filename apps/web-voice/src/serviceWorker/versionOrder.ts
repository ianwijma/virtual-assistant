// The order of Heem's versions, `X.Y.Z` and `X.Y.Z-rc.N`, as the server has it
// in `update/version.rs`: a release comes after its release candidates.

function partsOf(version: string): number[] | undefined {
  const found = /^v?(\d+)\.(\d+)\.(\d+)(?:-rc\.(\d+))?$/.exec(version);
  if (!found) return undefined;
  const [, major, minor, patch, candidate] = found;
  return [major, minor, patch, candidate ?? Number.POSITIVE_INFINITY].map(
    Number,
  );
}

export const isVersion = (text: unknown): text is string =>
  typeof text === "string" && partsOf(text) !== undefined;

/** False too when one of them is no version. */
export function isOlderVersion(version: string, than: string): boolean {
  const ours = partsOf(version);
  const theirs = partsOf(than);
  if (!ours || !theirs) return false;
  const at = ours.findIndex((part, index) => part !== theirs[index]);
  return at >= 0 && (ours[at] ?? 0) < (theirs[at] ?? 0);
}
