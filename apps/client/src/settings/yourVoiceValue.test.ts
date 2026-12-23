import { describe, expect, it } from "vitest";
import { yourVoiceValue } from "./YourVoicePage";

describe("the value of the row Your voice", () => {
  it("follows the board", () => {
    expect(yourVoiceValue(undefined)).toBeUndefined();
    expect(yourVoiceValue("start")).toBe("Not recorded");
    expect(yourVoiceValue("recording")).toBe("Recording");
    expect(yourVoiceValue("sending")).toBe("Recording");
    expect(yourVoiceValue("microphone_failed")).toBe("Not ready");
    expect(yourVoiceValue("recorded")).toBe("Recorded");
    expect(yourVoiceValue("new_wake_word")).toBe("Recorded");
  });
});
