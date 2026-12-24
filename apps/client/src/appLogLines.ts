// The page's errors and warnings, sent to the app's core, which keeps its last
// log lines for a bug report. Outside Tauri this does nothing.
import { invoke } from "@tauri-apps/api/core";

/** As many lines as the core keeps: older waiting ones would be dropped there. */
const LINES_WAITING_MAX = 200;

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

  // One call at a time, so a stalled core does not pile up calls.
  const send = async () => {
    if (sending) return;
    sending = true;
    while (waiting.length > 0) {
      try {
        await invoke("app_log_lines_keep", { lines: waiting.splice(0) });
      } catch {
        // A failed send is never logged, or it would loop.
      }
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
    if (line === lastLine) return;
    lastLine = line;
    waiting.push(line);
    if (waiting.length > LINES_WAITING_MAX) waiting.shift();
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
