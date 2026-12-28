// The panel's own last errors and warnings, for a report made here. Kept in
// memory only, and gone when the page is loaded again. Only messages are kept:
// an object could hold anything of the household.

/** As many lines, and as much of one, as the server keeps of an app. */
const LINES_KEPT = 200;
const LINE_CHARS_MAX = 180;

const lines: string[] = [];

/** What a value says of itself: a text, or the message of an error. */
function messageOf(value: unknown): string {
  try {
    if (value instanceof Error) return `${value.name}: ${value.message}`;
    if (typeof value === "object" && value !== null) return "[object]";
    return typeof value === "function" ? "[function]" : String(value);
  } catch {
    return "[unprintable]";
  }
}

const REMOVED = "[removed]";

/**
 * The text without what follows the `?` or the `#` of an address, and without
 * what looks like a token or a key: a known beginning, the value after a word
 * such as "token", or a long run of letters and digits.
 */
export function withoutSecrets(text: string): string {
  return text
    .replace(/\b([a-z][a-z\d+.-]*:\/\/[^\s?#"'<>]*)[?#][^\s"'<>)]*/gi, "$1")
    .replace(/(\/\/)[^\s/@]+@/g, "$1")
    .replace(/\b(bearer|basic)\s+[\w.~+/=-]+/gi, `$1 ${REMOVED}`)
    .replace(
      /\b([\w-]*(?:token|secret|password|passwd|credential|api[_-]?key|authorization)["']?\s*[:=]\s*["']?)(?!(?:bearer|basic)\b)[^\s"',;&)}]+/gi,
      `$1${REMOVED}`,
    )
    .replace(
      /\b(?:gh[a-z]_|github_pat_|sk-|xox[a-z]-|AIza|eyJ)[\w.-]+/g,
      REMOVED,
    )
    .replace(/[\w+=-]{24,}/g, (run) =>
      /\d/.test(run) && /[a-z]/i.test(run) ? REMOVED : run,
    );
}

function keep(values: unknown[]) {
  const text = withoutSecrets(`[page] ${values.map(messageOf).join(" ")}`);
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
