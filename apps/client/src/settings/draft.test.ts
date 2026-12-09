import { expect, test } from "vitest";
import {
  applyOutcome,
  buildChanges,
  changeCount,
  changeSetting,
  discardDraft,
} from "./draft";
import { fakeSettingsStore } from "./store";

test("a change is saved and the draft empties", async () => {
  const store = fakeSettingsStore();
  const saved = await store.load();
  const draft = changeSetting(discardDraft(), "glass_level", "solid", saved);
  expect(changeCount(draft)).toBe(1);

  const outcome = await store.save(buildChanges(saved, draft));
  const next = applyOutcome(saved, draft, outcome);
  expect(changeCount(next.draft)).toBe(0);
  expect(next.refused).toEqual([]);

  const reloaded = await store.load();
  expect(reloaded.find((s) => s.setting_key === "glass_level")?.value).toBe(
    "solid",
  );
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

  const outcome = await store.save(buildChanges(saved, draft));
  expect(outcome.applied.map((s) => s.setting_key)).toEqual(["other_sounds"]);
  expect(outcome.refused).toHaveLength(1);
  expect(outcome.refused[0].current.value).toBe("compact-ish");

  const next = applyOutcome(saved, draft, outcome);
  expect(next.refused).toHaveLength(1);
  const reloaded = await store.load();
  expect(reloaded.find((s) => s.setting_key === "density")?.value).toBe(
    "compact-ish",
  );
  expect(next.saved.find((s) => s.setting_key === "density")?.version).toBe(2);
});
