import { expect, test } from "vitest";
import {
  chordShown,
  chordWords,
  fakeListeningApi,
  keysShown,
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

test("a letter is the one on the key, whatever the keyboard layout", () => {
  const ctrl = (code: string, key: string) =>
    keyTextOf({ ...press(code, { ctrlKey: true }), key });
  // The key with A on it, on a French keyboard.
  expect(ctrl("KeyQ", "a")).toBe("Control+KeyA");
  expect(ctrl("KeyM", "m")).toBe("Control+KeyM");
  // A Russian layout, and a digit that types a sign.
  expect(ctrl("KeyA", "ф")).toBe("Control+KeyA");
  expect(ctrl("Digit1", "&")).toBe("Control+Digit1");
});

test("Tauri key text is shown as a chord", () => {
  expect(chordShown("Control+Shift+Space")).toEqual(["Ctrl", "⇧", "Space"]);
  expect(chordShown("Alt+Digit1")).toEqual(["Alt", "1"]);
  expect(chordShown("Control+Alt+KeyH")).toEqual(["Ctrl", "Alt", "H"]);
  expect(chordWords("Control+Shift+Space")).toBe("Ctrl Shift Space");
});

test("The key the system reports is shown in place of the suggested one", () => {
  expect(keysShown("F9", { F9: "F10" })).toEqual(["F10"]);
  expect(keysShown("F9", { F9: "Ctrl + F10" })).toEqual(["Ctrl", "F10"]);
  expect(keysShown("Control+Shift+Space", {})).toEqual(["Ctrl", "⇧", "Space"]);
});

test("Off is saved even when the keys are refused, and the keys stay in the draft", async () => {
  const api = fakeListeningApi();
  await api.setAlways(true);
  const draft = { alwaysListeningOn: false, pushToTalkKeys: [""] };
  await expect(saveListening(api, draft)).rejects.toBeTruthy();
  const next = await api.read();
  expect(next.alwaysListeningOn).toBe(false);
  expect(normalise(draft, next)).toEqual({ pushToTalkKeys: [""] });
});

test("Save sends the switch and the keys, and the draft empties", async () => {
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
