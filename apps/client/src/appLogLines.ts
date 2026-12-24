// The page's errors and warnings, sent to the app's core, which keeps its last
// log lines for a bug report. Outside Tauri this does nothing.
import { invoke } from "@tauri-apps/api/core";

function describe(value: unknown): string {
  if (typeof value !== "object" || value === null || value instanceof Error) {
    return String(value);
  }
  try {
    return JSON.stringify(value);
  } catch {
    return String(value);
  }
}

export function keepPageLogLines(): void {
  if (!("__TAURI_INTERNALS__" in window)) return;
  let lastLine = "";
  const keep = (values: unknown[]) => {
    const line = `[page] ${values.map(describe).join(" ")}`;
    if (line === lastLine) return;
    lastLine = line;
    // A failed send is never logged, or it would loop.
    invoke("app_log_line_keep", { line }).catch(() => {});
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
