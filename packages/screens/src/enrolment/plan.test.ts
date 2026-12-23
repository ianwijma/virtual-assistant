import type { EnrolmentState, VoicePartState } from "@heem/bridge";
import { describe, expect, it } from "vitest";
import {
  newWakeWords,
  pageScreen,
  promptFor,
  quietNames,
  type RecordedPlannedTake,
  stripFor,
  submitBody,
  takesToRecord,
} from "./plan";

function sentence(index: number, toRecord = true): VoicePartState {
  return {
    part: { kind: "sentence", index, text: `Sentence text ${index}` },
    recordings_kept: toRecord ? 0 : 1,
    recordings_needed: 1,
    to_record: toRecord,
  };
}

function wakeWord(
  phrase: string,
  assistantName: string,
  toRecord = true,
): VoicePartState {
  return {
    part: {
      kind: "wake_word",
      phrase,
      assistant: `assistant-${assistantName}`,
      assistant_name: assistantName,
    },
    recordings_kept: toRecord ? 0 : 5,
    recordings_needed: 5,
    to_record: toRecord,
  };
}

const twoAssistants: EnrolmentState = {
  parts: [
    sentence(1),
    sentence(2),
    wakeWord("Hey Juno", "Juno"),
    wakeWord("Hey Bo", "Bo"),
  ],
};

describe("takesToRecord", () => {
  it("takes the sentences, then each wake word five times, assistant after assistant", () => {
    const takes = takesToRecord(twoAssistants, "all");
    expect(takes).toHaveLength(2 + 5 + 5);
    expect(takes.slice(0, 2).map((take) => take.kind)).toEqual([
      "sentence",
      "sentence",
    ]);
    expect(takes[2]).toMatchObject({
      phrase: "Hey Juno",
      numberInPart: 1,
      totalInPart: 5,
    });
    expect(takes[11]).toMatchObject({
      phrase: "Hey Bo",
      numberInPart: 5,
      totalInPart: 5,
    });
  });

  it("takes only what is still to record in missing mode", () => {
    const state: EnrolmentState = {
      recorded_since: 1,
      parts: [
        sentence(1, false),
        wakeWord("Hey Juno", "Juno", false),
        wakeWord("Okay Juno", "Juno"),
      ],
    };
    const takes = takesToRecord(state, "missing");
    expect(takes).toHaveLength(5);
    expect(takes.every((take) => take.kind === "wake_word")).toBe(true);
    expect(pageScreen(state)).toBe("new_wake_word");
    expect(pageScreen({ ...state, recorded_since: undefined })).toBe("start");
    expect(newWakeWords(state)).toEqual([
      { phrase: "Okay Juno", assistantName: "Juno" },
    ]);
    expect(newWakeWords({ ...state, recorded_since: undefined })).toEqual([]);
  });
});

describe("what is shown and sent", () => {
  const takes = takesToRecord(twoAssistants, "all");
  const recorded: RecordedPlannedTake[] = takes.map((take, position) => ({
    take,
    recording: {
      frames: [{ samples: [position] }],
      veryQuiet: position === 1 || position === 5,
      cutAtLimit: false,
    },
  }));

  it("sends one recording per take with the kind of its part", () => {
    const { recordings } = submitBody(recorded);
    expect(recordings).toHaveLength(12);
    expect(recordings[1]).toEqual({
      kind: { kind: "sentence", index: 2 },
      frames: [{ samples: [1] }],
    });
    expect(recordings[5].kind).toEqual({
      kind: "wake_word",
      phrase: "Hey Juno",
    });
  });

  it("names the very quiet takes", () => {
    expect(quietNames(recorded)).toEqual(["Sentence 2", "“Hey Juno”, 4 of 5"]);
  });

  it("names the assistant from the second one on and strips per assistant", () => {
    expect(
      stripFor(takes, 4).map((step) => `${step.label}:${step.state}`),
    ).toEqual(["Sentences:done", "Juno:current", "Bo:todo"]);
    expect(promptFor(takes, 2)).toMatchObject({ namesAssistant: false });
    expect(promptFor(takes, 7)).toMatchObject({
      assistantName: "Bo",
      namesAssistant: true,
    });
  });
});
