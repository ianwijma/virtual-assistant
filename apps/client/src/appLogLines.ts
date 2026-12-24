// The page's errors and warnings, sent to the app's core, which keeps its last
// log lines for a bug report. Outside Tauri this does nothing.
import { invoke } from "@tauri-apps/api/core";

/** As many lines as the core keeps: older waiting ones would be dropped there. */
const LINES_WAITING_MAX = 200;
/** The most characters the core keeps of one line. */
const LINE_CHARS_MAX = 180;
/** How long one call may take before the next lines are sent. */
const CALL_WAIT_MS = 10_000;
/** A call cannot be cancelled: with this many never settled, sending stops. */
const CALLS_UNSETTLED_MAX = 5;

/** The first characters of a line, as code points, in a string of its own. */
const cut = (line: string): string =>
  Array.from(line.slice(0, 2 * LINE_CHARS_MAX))
    .slice(0, LINE_CHARS_MAX)
    .join("");

/** A value as text. Never throws. */
function describe(value: unknown): string {
  try {
    if (
      typeof value === "object" &&
      value !== null &&
      !(value instanceof Error)
    ) {
      return JSON.stringify(value) ?? String(value);
    }
    return String(value);
  } catch {
    return "[unprintable]";
  }
}

export function keepPageLogLines(): void {
  if (!("__TAURI_INTERNALS__" in window)) return;
  const waiting: string[] = [];
  let sending = false;
  let describing = false;
  let lastLine = "";

  let unsettled = 0;

  /** One call, waited for no longer than `CALL_WAIT_MS`. */
  const call = async (lines: string[]) => {
    let late = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const settled = invoke("app_log_lines_keep", { lines })
      // A failed send is never logged, or it would loop.
      .then(
        () => true,
        () => false,
      )
      .then((taken) => {
        if (late) {
          unsettled--;
          void send();
        }
        return taken;
      });
    const givenUp = new Promise<boolean>((resolve) => {
      timer = setTimeout(() => {
        late = true;
        unsettled++;
        resolve(false);
      }, CALL_WAIT_MS);
    });
    const taken = await Promise.race([settled, givenUp]);
    clearTimeout(timer);
    // The line did not arrive: a repeat of it is sent again.
    if (!taken) lastLine = "";
  };
  // One call at a time, so a stalled core does not pile up calls.
  const send = async () => {
    if (sending) return;
    sending = true;
    while (waiting.length > 0 && unsettled < CALLS_UNSETTLED_MAX) {
      await call(waiting.splice(0));
    }
    sending = false;
  };
  const keep = (values: unknown[]) => {
    // Describing a value can run its `toJSON`, which may log again.
    if (describing) return;
    describing = true;
    // Half an emoji is refused by the call on Android, so it is replaced.
    const line = `[page] ${values.map(describe).join(" ")}`.replace(
      /\p{Surrogate}/gu,
      "\uFFFD",
    );
    describing = false;
    // Cut before waiting, so large values are not held while a call stalls.
    const lines = line.split(/\r?\n/).slice(-LINES_WAITING_MAX).map(cut);
    const kept = lines.join("\n");
    if (kept === lastLine) return;
    lastLine = kept;
    waiting.push(...lines);
    waiting.splice(0, waiting.length - LINES_WAITING_MAX);
    void send();
  };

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
