import { expect, test } from "vitest";
import { shownAssistantOf } from "./useShownAssistant";

const juno = { assistantId: "a1", name: "Juno" };
const heem = { assistantId: "a2", name: "Heem" };

test("the wanted assistant shows while it is on the device", () => {
  const session = { assistants: [juno, heem] };
  expect(shownAssistantOf(session, "a2")).toEqual(heem);
  expect(shownAssistantOf(session, undefined)).toEqual(juno);
});

test("one that was taken off the device gives way to the oldest left", () => {
  expect(shownAssistantOf({ assistants: [juno] }, "a2")).toEqual(juno);
});

test("the wanted one stands until the server has listed the assistants", () => {
  expect(shownAssistantOf({ assistantId: "a1" }, "a2").assistantId).toBe("a2");
  expect(shownAssistantOf({ assistantId: "a1" }, undefined).assistantId).toBe(
    "a1",
  );
});
