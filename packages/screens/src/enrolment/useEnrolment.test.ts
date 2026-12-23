import type { EnrolmentState, VoicePartState } from "@heem/bridge";
import { describe, expect, it } from "vitest";
import { takesToRecord } from "./plan";
import { enrolmentReducer, initialModel } from "./useEnrolment";

function sentence(index: number): VoicePartState {
  return {
    part: { kind: "sentence", index, text: `Sentence text ${index}` },
    recordings_kept: 0,
    recordings_needed: 1,
    to_record: true,
  };
}

function wakeWord(phrase: string): VoicePartState {
  return {
    part: {
      kind: "wake_word",
      phrase,
      assistant: "assistant-juno",
      assistant_name: "Juno",
    },
    recordings_kept: 0,
    recordings_needed: 5,
    to_record: true,
  };
}

describe("try again after a refusal", () => {
  const before: EnrolmentState = {
    parts: [sentence(1), wakeWord("Hey Juno")],
  };
  const takes = takesToRecord(before, "all");
  const recorded = takes.map((take, position) => ({
    take,
    recording: {
      frames: [{ samples: [position] }],
      veryQuiet: false,
      cutAtLimit: false,
    },
  }));
  const notSaved = {
    ...initialModel,
    voice: before,
    phase: {
      name: "not_saved" as const,
      why: "refused" as const,
      origin: "page" as const,
      mode: "all" as const,
      takes,
      recorded,
      attempt: 0,
    },
  };

  it("records only what is missing when a wake word was added", () => {
    const after: EnrolmentState = {
      parts: [sentence(1), wakeWord("Hey Juno"), wakeWord("Okay Juno")],
    };
    const changed = enrolmentReducer(notSaved, { type: "voice", voice: after });
    const next = enrolmentReducer(changed, { type: "try_again" });
    expect(next.phase).toMatchObject({
      name: "recording",
      index: recorded.length,
    });
    if (next.phase.name !== "recording") return;
    expect(next.phase.recorded).toHaveLength(recorded.length);
    expect(next.phase.takes).toHaveLength(recorded.length + 5);
  });
});
