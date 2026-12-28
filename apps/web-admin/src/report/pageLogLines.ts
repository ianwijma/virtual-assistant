// The panel's own last errors and warnings, for a report made here. Kept in
// memory only, and gone when the page is loaded again.

/** As many lines, and as much of one, as the server keeps of an app. */
const LINES_KEPT = 200;
const LINE_CHARS_MAX = 180;

const lines: string[] = [];
let describing = false;

/** A value as text. Never throws. */
function describe(value: unknown): string {
  try {
    return typeof value === "object" &&
      value !== null &&
      !(value instanceof Error)
      ? (JSON.stringify(value) ?? String(value))
      : String(value);
  } catch {
    return "[unprintable]";
  }
}

function keep(values: unknown[]) {
  // Describing a value can run its `toJSON`, which may log again.
  if (describing) return;
  describing = true;
  const text = `[page] ${values.map(describe).join(" ")}`;
  describing = false;
  for (const line of text.split(/\r?\n/).slice(-LINES_KEPT)) {
    const cut = Array.from(line.slice(0, 2 * LINE_CHARS_MAX));
    lines.push(cut.slice(0, LINE_CHARS_MAX).join(""));
  }
  lines.splice(0, lines.length - LINES_KEPT);
}

/** The browser, and then the kept lines, the oldest first. */
export function pageLogLines(): string[] {
  const browser = `[page] browser: ${navigator.userAgent}`;
  return [browser, ...lines.slice(1 - LINES_KEPT)];
}

/** Start keeping them. Called once, before the panel draws. */
export function keepPageLogLines(): void {
  window.addEventListener("error", (event) => {
    keep([event.message, `at ${event.filename}:${event.lineno}`]);
  });
  window.addEventListener("unhandledrejection", (event) => {
    keep(["Unhandled rejection:", event.reason]);
  });
  for (const level of ["error", "warn"] as const) {
    const original = console[level].bind(console);
    console[level] = (...values: unknown[]) => {
      original(...values);
      keep(values);
    };
  }
}
