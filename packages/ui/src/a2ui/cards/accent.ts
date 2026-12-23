/** The accent class of a person, from the accent setting the server holds. */
export function accentClassOf(accent: unknown): string {
  const name =
    typeof accent === "string"
      ? accent
      : accent && typeof accent === "object"
        ? ((accent as Record<string, unknown>).accent_name ??
          (accent as Record<string, unknown>).name)
        : undefined;
  return typeof name === "string" && /^[a-z-]+$/.test(name)
    ? `accent-${name}`
    : "";
}
