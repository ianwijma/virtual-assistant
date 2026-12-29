/** The numbers of a version, such as 1.2.3-rc.4. A finished one comes after its candidates. */
function numbersOf(version: string): number[] | undefined {
  const found = /^v?(\d+)\.(\d+)\.(\d+)(?:-[a-z]+\.?(\d+))?/i.exec(version);
  if (!found) return undefined;
  const [, major, minor, patch, candidate] = found;
  return [
    Number(major),
    Number(minor),
    Number(patch),
    candidate === undefined ? Number.POSITIVE_INFINITY : Number(candidate),
  ];
}

/** Which of the two is behind. Undefined when they are the same, or cannot be compared. */
export function olderVersion(
  appVersion: string,
  serverVersion: string,
): "app" | "server" | undefined {
  const app = numbersOf(appVersion);
  const server = numbersOf(serverVersion);
  if (!app || !server) return undefined;
  for (const [index, number] of app.entries()) {
    const other = server[index] as number;
    if (number !== other) return number < other ? "app" : "server";
  }
  return undefined;
}
