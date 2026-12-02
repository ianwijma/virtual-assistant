// The type test: the same series of key presses, typed into the launcher's
// search field at a steady pace, so both ways of drawing get the same input.
import { keySamples, resetKeySamples } from "./hud";

export interface TypeResult {
  median: number;
  p95: number;
  n: number;
}

/** 30 presses: type a word, delete it, type two more, delete part of it. */
const SERIES = `settings${"\b".repeat(8)}open file${"\b".repeat(5)}`;
const PACE_MS = 130;

function setValue(input: HTMLInputElement, value: string) {
  // The native setter, so that React sees the change.
  const set = Object.getOwnPropertyDescriptor(
    HTMLInputElement.prototype,
    "value",
  )?.set;
  set?.call(input, value);
  input.dispatchEvent(new Event("input", { bubbles: true }));
}

function pick(sorted: number[], q: number) {
  return sorted[Math.min(sorted.length - 1, Math.floor(sorted.length * q))];
}

/** Starts a run. Returns the function that cancels it. */
export function runTypeTest(done: (r: TypeResult | null) => void): () => void {
  const input = document.querySelector<HTMLInputElement>(".search-input");
  if (!input) {
    done(null);
    return () => {};
  }
  let timer = 0;
  let i = 0;
  input.focus();
  if (input.value) setValue(input, "");
  const finish = () => {
    const s = keySamples().sort((a, b) => a - b);
    done(
      s.length
        ? { median: pick(s, 0.5), p95: pick(s, 0.95), n: s.length }
        : null,
    );
  };
  const step = () => {
    if (i >= SERIES.length) {
      timer = window.setTimeout(finish, 800);
      return;
    }
    const ch = SERIES[i++];
    const key = ch === "\b" ? "Backspace" : ch;
    input.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true }));
    setValue(input, ch === "\b" ? input.value.slice(0, -1) : input.value + ch);
    timer = window.setTimeout(step, PACE_MS);
  };
  // Let the clearing settle, then count from nothing.
  timer = window.setTimeout(() => {
    resetKeySamples();
    step();
  }, 400);
  return () => window.clearTimeout(timer);
}
