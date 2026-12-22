// The pure side of the enrolment flow: what is still to record, in which
// order, what is sent and how the recording screen is filled. No React here.

import type {
  AssistantId,
  AudioFrame,
  EnrolmentRecording,
  EnrolmentState,
  Submit,
  VoicePartState,
} from "@heem/bridge";
import type {
  FigureOnScreen,
  StripStep,
  TakeDot,
  TakePrompt,
  WakeWordName,
} from "./screen";

/**
 * "all": every part (the first recording and Record again).
 * "missing": only the parts that are still to record (a new wake word).
 */
export type RecordingMode = "all" | "missing";

/** One take to record. */
export type PlannedTake =
  | {
      kind: "sentence";
      index: number;
      text: string;
      /** The assistant whose wake word comes next: the figure while reading. */
      assistantName: string;
      assistant: AssistantId | undefined;
      numberInPart: number;
      totalInPart: number;
    }
  | {
      kind: "wake_word";
      phrase: string;
      assistantName: string;
      assistant: AssistantId;
      numberInPart: number;
      totalInPart: number;
    };

/** What the recorder gave for a take. */
export type RecordedTake = {
  frames: AudioFrame[];
  veryQuiet: boolean;
  cutAtLimit: boolean;
};

/** A take and what was recorded for it. */
export type RecordedPlannedTake = {
  take: PlannedTake;
  recording: RecordedTake;
};

/** The page the person sees when no recording runs. */
export type PageScreen = "start" | "recorded" | "new_wake_word";

function isSelected(part: VoicePartState, mode: RecordingMode): boolean {
  return mode === "all" || part.to_record;
}

function timesNeeded(part: VoicePartState): number {
  return Math.max(1, part.recordings_needed);
}

/** The first wake word part of the state, for the figure of the sentences. */
function firstWakeWordPart(parts: VoicePartState[]) {
  for (const part of parts) {
    if (part.part.kind === "wake_word") return part.part;
  }
  return undefined;
}

/**
 * The takes still to record, in order: the sentences by their index, then the
 * wake words, assistant after assistant, each as often as it is needed.
 */
export function takesToRecord(
  state: EnrolmentState,
  mode: RecordingMode,
): PlannedTake[] {
  const chosen = state.parts.filter((part) => isSelected(part, mode));
  const figureWakeWord =
    firstWakeWordPart(chosen) ?? firstWakeWordPart(state.parts);

  const sentenceTakes: PlannedTake[] = [];
  const sentenceParts = chosen
    .filter((part) => part.part.kind === "sentence")
    .sort((a, b) =>
      a.part.kind === "sentence" && b.part.kind === "sentence"
        ? a.part.index - b.part.index
        : 0,
    );
  for (const part of sentenceParts) {
    if (part.part.kind !== "sentence") continue;
    for (let time = 0; time < timesNeeded(part); time++) {
      sentenceTakes.push({
        kind: "sentence",
        index: part.part.index,
        text: part.part.text,
        assistantName: figureWakeWord?.assistant_name ?? "",
        assistant: figureWakeWord?.assistant,
        numberInPart: sentenceTakes.length + 1,
        totalInPart: 0,
      });
    }
  }
  for (const take of sentenceTakes) take.totalInPart = sentenceTakes.length;

  const wakeWordTakes: PlannedTake[] = [];
  for (const part of chosen) {
    if (part.part.kind !== "wake_word") continue;
    const total = timesNeeded(part);
    for (let time = 1; time <= total; time++) {
      wakeWordTakes.push({
        kind: "wake_word",
        phrase: part.part.phrase,
        assistantName: part.part.assistant_name,
        assistant: part.part.assistant,
        numberInPart: time,
        totalInPart: total,
      });
    }
  }
  return [...sentenceTakes, ...wakeWordTakes];
}

/**
 * Which page shows when nothing records: the start page while no voice is
 * recorded, the page of a new wake word when a voice is recorded and only wake
 * words are still to record, else the page of the recorded voice.
 */
export function pageScreen(state: EnrolmentState): PageScreen {
  if (state.recorded_since === undefined) return "start";
  const toRecord = state.parts.filter((part) => part.to_record);
  if (
    toRecord.length > 0 &&
    toRecord.every((part) => part.part.kind === "wake_word")
  ) {
    return "new_wake_word";
  }
  return "recorded";
}

/** The wake words with their assistants, each once, in order. */
export function wakeWordNames(
  state: EnrolmentState,
  mode: RecordingMode,
): WakeWordName[] {
  const names: WakeWordName[] = [];
  for (const part of state.parts) {
    if (part.part.kind !== "wake_word" || !isSelected(part, mode)) continue;
    const { phrase, assistant_name: assistantName } = part.part;
    if (
      !names.some(
        (name) =>
          name.phrase === phrase && name.assistantName === assistantName,
      )
    ) {
      names.push({ phrase, assistantName });
    }
  }
  return names;
}

/**
 * The wake words still to record while a voice is recorded: what the card of
 * a new wake word offers. Empty while no voice is recorded.
 */
export function newWakeWords(state: EnrolmentState): WakeWordName[] {
  if (state.recorded_since === undefined) return [];
  return wakeWordNames(state, "missing");
}

/** The name of the first assistant of the state: whose voice page it is. */
export function firstAssistantName(state: EnrolmentState): string {
  return firstWakeWordPart(state.parts)?.assistant_name ?? "";
}

/** The name of the assistant of the first wake word among these takes. */
export function firstWakeWordAssistantName(
  takes: PlannedTake[],
  state: EnrolmentState,
): string {
  const wakeWord = takes.find((take) => take.kind === "wake_word");
  return (
    wakeWord?.assistantName ??
    takes[0]?.assistantName ??
    firstAssistantName(state)
  );
}

/** A name for each take: what it asks for, and which time of that it is. */
function takeKeys(takes: PlannedTake[]): string[] {
  const seen = new Map<string, number>();
  return takes.map((take) => {
    const base =
      take.kind === "sentence"
        ? `sentence:${take.index}:${take.text}`
        : `wake_word:${take.assistant}:${take.phrase}`;
    const time = (seen.get(base) ?? 0) + 1;
    seen.set(base, time);
    return `${base}#${time}`;
  });
}

/**
 * Which of the planned takes are already recorded (`kept`, in planned order,
 * with the planned take) and which are still to record (`missing`).
 */
export function reconcileTakes(
  planned: PlannedTake[],
  recorded: RecordedPlannedTake[],
): { kept: RecordedPlannedTake[]; missing: PlannedTake[] } {
  const recordedKeys = takeKeys(recorded.map(({ take }) => take));
  const byKey = new Map(
    recorded.map((entry, position) => [recordedKeys[position], entry]),
  );
  const plannedKeys = takeKeys(planned);
  const kept: RecordedPlannedTake[] = [];
  const missing: PlannedTake[] = [];
  planned.forEach((take, position) => {
    const entry = byKey.get(plannedKeys[position]);
    if (entry) kept.push({ take, recording: entry.recording });
    else missing.push(take);
  });
  return { kept, missing };
}

/** What goes to the server: one recording per take. */
export function submitBody(recorded: RecordedPlannedTake[]): Submit {
  const recordings: EnrolmentRecording[] = recorded.map(
    ({ take, recording }) => ({
      kind:
        take.kind === "sentence"
          ? { kind: "sentence", index: take.index }
          : { kind: "wake_word", phrase: take.phrase },
      frames: recording.frames,
    }),
  );
  return { recordings };
}

/** What a very quiet take is called on screen 10. */
function takeName(take: PlannedTake): string {
  return take.kind === "sentence"
    ? `Sentence ${take.numberInPart}`
    : `“${take.phrase}”, ${take.numberInPart} of ${take.totalInPart}`;
}

/** The names of the very quiet recordings, in order. */
export function quietNames(recorded: RecordedPlannedTake[]): string[] {
  return recorded
    .filter(({ recording }) => recording.veryQuiet)
    .map(({ take }) => takeName(take));
}

/** The seconds the page says: 40, and 15 more for each further wake word. */
export function aboutSeconds(
  wakeWordCount: number,
  mode: RecordingMode = "all",
): number {
  const count = Math.max(1, wakeWordCount);
  return mode === "missing" ? 15 * count : 40 + 15 * (count - 1);
}

/** The steps of the strip: the sentences, then each assistant. */
type Step = { label: string; assistant: AssistantId | "sentences" };

function stepsOf(takes: PlannedTake[]): Step[] {
  const steps: Step[] = [];
  if (takes.some((take) => take.kind === "sentence")) {
    steps.push({ label: "Sentences", assistant: "sentences" });
  }
  const assistants: Step[] = [];
  for (const take of takes) {
    if (
      take.kind === "wake_word" &&
      !assistants.some((step) => step.assistant === take.assistant)
    ) {
      assistants.push({ label: take.assistantName, assistant: take.assistant });
    }
  }
  // One assistant: the step is just "Wake word".
  if (assistants.length === 1) assistants[0].label = "Wake word";
  return [...steps, ...assistants];
}

function stepOfTake(take: PlannedTake): Step["assistant"] {
  return take.kind === "sentence" ? "sentences" : take.assistant;
}

/** The strip while take number `index` runs. */
export function stripFor(takes: PlannedTake[], index: number): StripStep[] {
  const steps = stepsOf(takes);
  const current = takes[index];
  const currentStep = current
    ? steps.findIndex((step) => step.assistant === stepOfTake(current))
    : -1;
  return steps.map((step, position) => ({
    label: step.label,
    state:
      position < currentStep
        ? "done"
        : position === currentStep
          ? "current"
          : "todo",
  }));
}

/** What the person says in take number `index`. */
export function promptFor(takes: PlannedTake[], index: number): TakePrompt {
  const take = takes[index];
  if (take.kind === "sentence") {
    return {
      kind: "sentence",
      number: take.numberInPart,
      total: take.totalInPart,
      text: take.text,
    };
  }
  const assistants: AssistantId[] = [];
  for (const other of takes) {
    if (other.kind === "wake_word" && !assistants.includes(other.assistant)) {
      assistants.push(other.assistant);
    }
  }
  return {
    kind: "wake_word",
    phrase: take.phrase,
    assistantName: take.assistantName,
    number: take.numberInPart,
    total: take.totalInPart,
    namesAssistant: assistants.indexOf(take.assistant) >= 1,
  };
}

/** The dots below the card: before this take done, this take now, the rest to do. */
export function dotsFor(
  takes: PlannedTake[],
  index: number,
  paused: boolean,
): TakeDot[] {
  const take = takes[index];
  return Array.from({ length: take.totalInPart }, (_, position) =>
    position < take.numberInPart - 1
      ? "done"
      : position === take.numberInPart - 1
        ? paused
          ? "paused"
          : "current"
        : "todo",
  );
}

/** The figure: the assistant whose wake word comes next, resting while paused. */
export function figureFor(
  takes: PlannedTake[],
  index: number,
  paused: boolean,
): FigureOnScreen {
  const take = takes[index];
  const assistantName =
    take.kind === "wake_word"
      ? take.assistantName
      : (takes.slice(index).find((later) => later.kind === "wake_word")
          ?.assistantName ?? take.assistantName);
  return { assistantName, pose: paused ? "idle" : "listening" };
}
