/**
 * What a person typed and has not saved, kept for this tab: a phone may throw
 * a page away while another app is in front, and load it again afterwards. It
 * lives in the tab's session storage, so it ends with the tab. It is cleared
 * when it is saved, dropped, or the panel is for someone else.
 *
 * Each form has a name, such as `setup/mail`. Its first part says where it
 * belongs, so `forgetTyped("setup/")` clears the whole set-up.
 */
const TYPED_KEY = "heem.typed";

type KeptForms = Record<string, unknown>;

function read(): KeptForms {
  try {
    const kept: unknown = JSON.parse(sessionStorage.getItem(TYPED_KEY) ?? "{}");
    return typeof kept === "object" && kept !== null ? (kept as KeptForms) : {};
  } catch {
    return {};
  }
}

function write(forms: KeptForms) {
  try {
    if (Object.keys(forms).length === 0) sessionStorage.removeItem(TYPED_KEY);
    else sessionStorage.setItem(TYPED_KEY, JSON.stringify(forms));
  } catch {
    // Storage is blocked or full: the form still works, it just forgets.
  }
}

/** What was kept of a form, if anything. */
export function keptTyped<T>(formName: string): T | undefined {
  return read()[formName] as T | undefined;
}

/** Keeps what is typed in a form. Undefined: nothing is typed, forget it. */
export function keepTyped(formName: string, typed: unknown) {
  const forms = read();
  if (typed === undefined && !(formName in forms)) return;
  if (typed === undefined) delete forms[formName];
  else forms[formName] = typed;
  write(forms);
}

/** Forgets every form whose name starts with one of these. */
export function forgetTyped(...starts: string[]) {
  const forms = read();
  const left = Object.entries(forms).filter(
    ([formName]) => !starts.some((start) => formName.startsWith(start)),
  );
  write(Object.fromEntries(left));
}

/** The fields of a draft that differ from what is saved, if any. */
export function unsavedFields<T extends object>(
  saved: T,
  draft: T,
): Partial<T> | undefined {
  const before = saved as Record<string, unknown>;
  const unsaved = Object.entries(draft).filter(
    ([field, value]) => JSON.stringify(before[field]) !== JSON.stringify(value),
  );
  return unsaved.length === 0
    ? undefined
    : (Object.fromEntries(unsaved) as Partial<T>);
}

/** The rest of the name of the first kept form that starts with `start`. */
export function keptFormAfter(start: string): string | undefined {
  return Object.keys(read())
    .find((formName) => formName.startsWith(start))
    ?.slice(start.length);
}
