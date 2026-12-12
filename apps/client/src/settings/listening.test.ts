import { expect, test } from "vitest";
import {
  chordShown,
  chordWords,
  fakeListeningApi,
  keyTextOf,
} from "./listening";
import {
  listeningChangeCount,
  normalise,
  saveListening,
} from "./listeningDraft";

const press = (code: string, mods: Partial<Record<string, boolean>> = {}) => ({
  code,
  ctrlKey: false,
  altKey: false,
  shiftKey: false,
  metaKey: false,
  ...mods,
});

test("a key event becomes Tauri key text, and none without a modifier", () => {
  expect(keyTextOf(press("Space", { ctrlKey: true, shiftKey: true }))).toBe(
    "Control+Shift+Space",
  );
  expect(keyTextOf(press("KeyH", { ctrlKey: true, altKey: true }))).toBe(
    "Control+Alt+KeyH",
  );
  expect(keyTextOf(press("F5", { metaKey: true }))).toBe("Super+F5");
  expect(keyTextOf(press("F9"))).toBe("F9");
  expect(keyTextOf(press("F24"))).toBe("F24");
  expect(keyTextOf(press("F25"))).toBeNull();
  expect(keyTextOf(press("KeyH"))).toBeNull();
  expect(keyTextOf(press("ControlLeft", { ctrlKey: true }))).toBeNull();
});

test("Tauri key text is shown as a chord", () => {
  expect(chordShown("Control+Shift+Space")).toEqual(["Ctrl", "⇧", "Space"]);
  expect(chordShown("Alt+Digit1")).toEqual(["Alt", "1"]);
  expect(chordShown("Control+Alt+KeyH")).toEqual(["Ctrl", "Alt", "H"]);
  expect(chordWords("Control+Shift+Space")).toBe("Ctrl Shift Space");
});

test("Save sends the keys, then the switch, and the draft empties", async () => {
  const api = fakeListeningApi();
  const saved = await api.read();
  const draft = {
    alwaysListeningOn: true,
    pushToTalkKeys: ["Control+Shift+Space", "F9"],
  };
  expect(listeningChangeCount(draft)).toBe(2);
  await saveListening(api, draft);
  const next = await api.read();
  expect(next.pushToTalkKeys).toEqual(draft.pushToTalkKeys);
  expect(next.alwaysListeningOn).toBe(true);
  expect(normalise(draft, next)).toEqual({});
  expect(normalise(draft, saved)).toEqual(draft);
});
