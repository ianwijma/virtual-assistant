/** The time zone this browser is in, such as `Europe/Amsterdam`. */
export function browserTimeZone(): string {
  return Intl.DateTimeFormat().resolvedOptions().timeZone || "UTC";
}

/** Every time zone to choose from, with the chosen one always among them. */
export function timeZoneOptions(chosen: string) {
  const names = new Set([...Intl.supportedValuesOf("timeZone"), "UTC"]);
  if (chosen !== "") names.add(chosen);
  return [...names]
    .sort()
    .map((name) => ({ value: name, label: name.replaceAll("_", " ") }));
}

/**
 * The time on the clock in a zone now, as "14:05". Undefined for a zone this
 * browser does not know: the server may know newer ones.
 */
export function timeIn(timeZone: string, now = new Date()): string | undefined {
  try {
    return new Intl.DateTimeFormat("en-GB", {
      hour: "2-digit",
      minute: "2-digit",
      timeZone,
    }).format(now);
  } catch {
    return undefined;
  }
}
