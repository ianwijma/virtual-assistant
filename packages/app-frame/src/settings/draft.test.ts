import { expect, test } from "vitest";
import {
  applyOutcome,
  buildChanges,
  changeCount,
  changeSetting,
  discardDraft,
  dismissNotSaved,
  draftAfterSave,
  mergeNotSaved,
  type NotSaved,
} from "./draft";
import { fakeSettingsStore } from "./store";

test("a change is saved and the draft empties", async () => {
  const store = fakeSettingsStore();
  const saved = await store.load();
  const draft = changeSetting(discardDraft(), "glass_level", "solid", saved);
  expect(changeCount(draft)).toBe(1);

  const sent = buildChanges(saved, draft);
  const outcome = await store.save(sent);
  const next = applyOutcome(saved, sent, outcome);
  expect(changeCount(draftAfterSave(sent, draft))).toBe(0);
  expect(next.notSaved).toEqual([]);

  const reloaded = await store.load();
  expect(reloaded.find((s) => s.setting_key === "glass_level")?.value).toBe(
    "solid",
  );
});

test("an edit is based on the version it was made from, not a newer snapshot", async () => {
  const saved = await fakeSettingsStore().load();
  const draft = changeSetting(discardDraft(), "density", "roomy", saved);
  const newer = saved.map((s) =>
    s.setting_key === "density" ? { ...s, version: 9 } : s,
  );
  const [change] = buildChanges(newer, draft, { density: 3 });
  expect(change.based_on).toBe(3);
});

test("changing back to the saved value leaves no change", async () => {
  const saved = await fakeSettingsStore().load();
  let draft = changeSetting(discardDraft(), "density", "roomy", saved);
  expect(changeCount(draft)).toBe(1);
  draft = changeSetting(draft, "density", "compact", saved);
  expect(changeCount(draft)).toBe(0);
});

test("a stale change is refused with the current value, the rest applied", async () => {
  const store = fakeSettingsStore();
  const saved = await store.load();
  let draft = changeSetting(discardDraft(), "density", "roomy", saved);
  draft = changeSetting(draft, "other_sounds", false, saved);
  store.setBehindTheBack("density", "compact-ish");

  const sent = buildChanges(saved, draft);
  const outcome = await store.save(sent);
  expect(outcome.applied.map((s) => s.setting_key)).toEqual(["other_sounds"]);
  expect(outcome.refused).toHaveLength(1);
  expect(outcome.refused[0].current).toBe("compact-ish");
  expect(outcome.denied).toEqual([]);

  const next = applyOutcome(saved, sent, outcome);
  expect(next.notSaved).toHaveLength(1);
  expect(next.notSaved[0].change.setting_key).toBe("density");
  const reloaded = await store.load();
  expect(reloaded.find((s) => s.setting_key === "density")?.value).toBe(
    "compact-ish",
  );
  expect(next.saved.find((s) => s.setting_key === "density")?.version).toBe(2);
});

test("a change made while a save is in flight survives the save", async () => {
  const store = fakeSettingsStore();
  const saved = await store.load();
  let draft = changeSetting(discardDraft(), "density", "roomy", saved);
  draft = changeSetting(draft, "glass_level", "solid", saved);
  const sent = buildChanges(saved, draft);

  // While the save is in flight: glass level changes again, a new one is added.
  let latest = changeSetting(draft, "glass_level", "thicker", saved);
  latest = changeSetting(latest, "other_sounds", false, saved);

  expect(draftAfterSave(sent, latest)).toEqual({
    glass_level: "thicker",
    other_sounds: false,
  });
});

test("a later save keeps earlier unanswered refusals", () => {
  const entry = (settingKey: string, value: string): NotSaved => ({
    kind: "denied",
    change: { change: settingKey, setting_key: settingKey, value } as never,
  });
  const merged = mergeNotSaved(
    [entry("density", "a"), entry("glass_level", "b")],
    [entry("density", "c")],
  );
  expect(merged.map((e) => e.change.setting_key)).toEqual([
    "glass_level",
    "density",
  ]);
  expect(merged[1].change.value).toBe("c");
});

test("dismissing one refusal keeps the others", async () => {
  const store = fakeSettingsStore();
  const saved = await store.load();
  let draft = changeSetting(discardDraft(), "density", "roomy", saved);
  draft = changeSetting(draft, "glass_level", "solid", saved);
  store.setBehindTheBack("density", "compact-ish");
  store.setBehindTheBack("glass_level", "thicker");

  const sent = buildChanges(saved, draft);
  const next = applyOutcome(saved, sent, await store.save(sent));
  expect(next.notSaved).toHaveLength(2);

  const left = dismissNotSaved(next.notSaved, "density");
  expect(left.map((entry) => entry.change.setting_key)).toEqual([
    "glass_level",
  ]);
});
