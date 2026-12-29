import { expect, test } from "vitest";
import { type MicrophoneInput, microphoneOptions } from "./microphone";

const input = (id: string, name: string): MicrophoneInput => ({
  microphone_device_id: id,
  microphone_name: name,
});

test("the system default comes first, and a chosen input that is gone stays listed", () => {
  expect(microphoneOptions([input("a", "A"), input("b", "B")], null)).toEqual([
    { value: "", label: "System default" },
    { value: "a", label: "A" },
    { value: "b", label: "B" },
  ]);
  expect(
    microphoneOptions([input("a", "A")], input("gone", "Gone")).map(
      (option) => option.value,
    ),
  ).toEqual(["", "a", "gone"]);
});

test("two inputs with the same name have their own value and a numbered label", () => {
  expect(
    microphoneOptions(
      [input("usb-1", "USB Audio Device"), input("usb-2", "USB Audio Device")],
      null,
    ),
  ).toEqual([
    { value: "", label: "System default" },
    { value: "usb-1", label: "USB Audio Device (1)" },
    { value: "usb-2", label: "USB Audio Device (2)" },
  ]);
});
