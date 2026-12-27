type TypedField = HTMLInputElement | HTMLTextAreaElement;

// A search is not something to save, and a file or a tick has no words.
const wordless = new Set([
  "search",
  "checkbox",
  "radio",
  "range",
  "file",
  "button",
  "submit",
  "hidden",
]);

function isTypedField(target: EventTarget): target is TypedField {
  return (
    target instanceof HTMLTextAreaElement ||
    (target instanceof HTMLInputElement && !wordless.has(target.type))
  );
}

/** The fields a person typed in, with the words each had before. */
export type TypedFields = Map<TypedField, string>;

/**
 * Remembers a field at its first input. React has not drawn the new words yet
 * then, so its default value still is what stood there.
 */
export function noteTyping(fields: TypedFields, target: EventTarget): void {
  if (isTypedField(target) && !fields.has(target)) {
    fields.set(target, target.defaultValue);
  }
}

/** Whether a field that is still there holds other words than before. */
export function holdsTyping(fields: TypedFields): boolean {
  return [...fields].some(
    ([field, before]) =>
      field.isConnected && field.value.trim() !== before.trim(),
  );
}

/** Words and lists as they count for a change: outer spaces do not. */
function settled(value: unknown): string {
  return JSON.stringify(typeof value === "string" ? value.trim() : value) ?? "";
}

/**
 * The names of the values that differ, for the `unsaved` of a `Sheet`: give
 * the form as it opened and as it is now, each value under its field's label.
 */
export function changedNames(
  before: Readonly<Record<string, unknown>>,
  now: Readonly<Record<string, unknown>>,
): string[] {
  return Object.keys(now).filter(
    (name) => settled(before[name]) !== settled(now[name]),
  );
}
