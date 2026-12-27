// The numbers that decide when a person is done talking, and when they talk
// over an answer. The server keeps milliseconds; the panel shows seconds.
// The Speech page sets them for the household, a device's page for that device.

/** When a change of these numbers starts to hold. */
export const COUNTS_WHEN_IDLE =
  "A change counts within a minute, once the device is idle.";

/** The silence that ends a person's turn. */
export const TURN_END_KEY = "turn_end_silence_ms";
/** What holds while nothing is set (apps/server/src/bootstrap/voice_session.rs). */
export const DEFAULT_TURN_END_MS = 600;
/** The three waits a person chooses from. The server takes 300 to 5000. */
export const TURN_END_CHOICES = [
  { ms: 400, label: "Short" },
  { ms: DEFAULT_TURN_END_MS, label: "Normal" },
  { ms: 1500, label: "Long" },
] as const;

/** The three interruption numbers: one setting of the server, with three fields. */
export const INTERRUPTION_KEY = "interruption_numbers";

/** The three numbers as typed, in seconds. */
export type InterruptionTexts = {
  pauseAfter: string;
  silenceReset: string;
  resumeAfter: string;
};

export type InterruptionField = {
  name: keyof InterruptionTexts;
  /** The field of the server's object. */
  wireName: string;
  label: string;
  hint: string;
  min: number;
  max: number;
  /** What holds while nothing is set (crates/voice/src/stream/interruption.rs). */
  defaultMs: number;
};

export const INTERRUPTION_FIELDS: readonly InterruptionField[] = [
  {
    name: "pauseAfter",
    wireName: "interruption_pause_after_ms",
    label: "Heem stops talking after",
    hint: "This much speech from you. Lower: a television stops Heem more often.",
    min: 100,
    max: 10_000,
    defaultMs: 700,
  },
  {
    name: "silenceReset",
    wireName: "interruption_silence_reset_ms",
    label: "Counting starts again after",
    hint: "This much silence, so a few short sounds do not add up.",
    min: 100,
    max: 5000,
    defaultMs: 500,
  },
  {
    name: "resumeAfter",
    wireName: "interruption_resume_after_ms",
    label: "Heem goes on after",
    hint: "This much silence, when it heard no words.",
    min: 500,
    max: 30_000,
    defaultMs: 4000,
  },
];

const secondsText = (ms: number) => String(ms / 1000);

/** "0.6 seconds", "1 second". */
export const secondsWords = (ms: number) =>
  `${ms / 1000} ${ms === 1000 ? "second" : "seconds"}`;

/** The typed seconds in whole milliseconds; NaN when it is not a number. */
function msOf(text: string): number {
  return text.trim() === ""
    ? Number.NaN
    : Math.round(Number(text.replace(",", ".")) * 1000);
}

/** What the server keeps, as the fields show it. A missing number has its default. */
export function interruptionTexts(kept: unknown): InterruptionTexts {
  const numbers = (kept ?? {}) as Record<string, unknown>;
  return Object.fromEntries(
    INTERRUPTION_FIELDS.map((field) => {
      const number = numbers[field.wireName];
      return [
        field.name,
        secondsText(typeof number === "number" ? number : field.defaultMs),
      ];
    }),
  ) as InterruptionTexts;
}

/** The three numbers as the server takes them. */
export function interruptionToWire(texts: InterruptionTexts) {
  return Object.fromEntries(
    INTERRUPTION_FIELDS.map((field) => [
      field.wireName,
      msOf(texts[field.name]),
    ]),
  );
}

/** What is wrong with a typed number, if anything. */
export function interruptionProblem(
  field: InterruptionField,
  text: string,
): string | undefined {
  const ms = msOf(text);
  return ms >= field.min && ms <= field.max
    ? undefined
    : `From ${field.min / 1000} to ${secondsWords(field.max)}.`;
}

/** Whether all three numbers can be saved. */
export function interruptionFits(texts: InterruptionTexts): boolean {
  return INTERRUPTION_FIELDS.every(
    (field) => interruptionProblem(field, texts[field.name]) === undefined,
  );
}

/**
 * The server keeps the three as one value. So that a save changes only what
 * was edited here, the edited ones go over what the server has now. With
 * nothing on the server the shown ones are saved.
 */
export function withInterruptionEdits(
  shownBefore: InterruptionTexts,
  draft: InterruptionTexts,
  keptNow: unknown,
): InterruptionTexts {
  if (keptNow === undefined || keptNow === null) return draft;
  const merged = interruptionTexts(keptNow);
  for (const { name } of INTERRUPTION_FIELDS) {
    if (draft[name] !== shownBefore[name]) merged[name] = draft[name];
  }
  return merged;
}
