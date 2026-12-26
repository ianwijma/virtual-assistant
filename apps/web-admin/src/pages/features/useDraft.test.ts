import { describe, expect, it, vi } from "vitest";
import { createFakeFeaturesInterface } from "./features";
import { createDraftController } from "./useDraft";

const IAN = "ian@home.example";

async function routingController() {
  const features = createFakeFeaturesInterface();
  const controller = createDraftController(
    () => features.loadRouting(IAN),
    (routing, base) => features.saveRouting(IAN, routing, base),
  );
  await controller.load();
  return { features, controller };
}

describe("createDraftController", () => {
  it("loads, counts a change, saves it to the fake and counts zero", async () => {
    const { features, controller } = await routingController();
    const loaded = controller.getSnapshot();
    expect(loaded.changeCount).toBe(0);
    if (!loaded.draft) throw new Error("not loaded");

    controller.setDraft({ ...loaded.draft, personName: "Sam" });
    expect(controller.getSnapshot().changeCount).toBe(1);

    expect(await controller.save()).toBe(true);
    expect((await features.loadRouting(IAN)).personName).toBe("Sam");
    expect(controller.getSnapshot().changeCount).toBe(0);
    expect(controller.getSnapshot().saving).toBe(false);
  });

  it("discard restores the saved value", async () => {
    const { controller } = await routingController();
    const draft = controller.getSnapshot().draft;
    if (!draft) throw new Error("not loaded");
    controller.setDraft({ ...draft, quietWindows: [] });
    controller.discard();
    expect(controller.getSnapshot().changeCount).toBe(0);
    expect(controller.getSnapshot().draft?.quietWindows).toEqual(
      draft.quietWindows,
    );
  });

  it("keeps an edit made while the save is pending", async () => {
    const features = createFakeFeaturesInterface();
    let release: () => void = () => {};
    const gate = new Promise<void>((resolve) => {
      release = resolve;
    });
    const controller = createDraftController(
      () => features.loadRouting(IAN),
      async (routing, base) => {
        await gate;
        return features.saveRouting(IAN, routing, base);
      },
    );
    await controller.load();
    const draft = controller.getSnapshot().draft;
    if (!draft) throw new Error("not loaded");

    const windows = draft.quietWindows.slice(1);
    controller.setDraft({ ...draft, personName: "Sam" });
    const saving = controller.save();
    expect(controller.getSnapshot().saving).toBe(true);
    controller.setDraft({ ...draft, personName: "Sam", quietWindows: windows });
    release();
    await saving;

    const after = controller.getSnapshot();
    expect(after.saved?.personName).toBe("Sam");
    expect(after.draft?.quietWindows).toEqual(windows);
    expect(after.changeCount).toBe(1);
  });

  it("saving to leave also stores an edit made during a running save", async () => {
    const { features, controller } = await routingController();
    const draft = controller.getSnapshot().draft;
    if (!draft) throw new Error("not loaded");

    controller.setDraft({ ...draft, personName: "Sam" });
    void controller.save();
    controller.setDraft({ ...draft, personName: "Sam", quietWindows: [] });

    expect(await controller.saveToLeave()).toBe(true);
    expect(await features.loadRouting(IAN)).toMatchObject({
      personName: "Sam",
      quietWindows: [],
    });
  });

  it("an edit made during a save keeps what another admin added, and Discard after a lost answer loads again", async () => {
    type Page = { rules: { ruleKey: string; how: string }[] };
    const [mine, theirs] = [
      { ruleKey: "mine", how: "sound" },
      { ruleKey: "theirs", how: "sound" },
    ];
    let stored: Page = { rules: [mine] };
    let lost = false;
    const controller = createDraftController<Page>(
      async () => structuredClone(stored),
      async (draft) => {
        // The other admin's rule comes in with this save.
        stored = {
          rules: [
            ...draft.rules.filter((one) => one.ruleKey !== "theirs"),
            theirs,
          ],
        };
        if (lost) throw new Error("The connection was lost.");
        return structuredClone(stored);
      },
      undefined,
      true,
    );
    await controller.load();
    controller.setDraft({ rules: [{ ...mine, how: "spoken" }] });
    const saving = controller.save();
    controller.setDraft({ rules: [{ ...mine, how: "silently" }] });
    await saving;
    expect(controller.getSnapshot().draft?.rules).toEqual([
      { ...mine, how: "silently" },
      theirs,
    ]);
    expect(controller.getSnapshot().changeCount).toBe(1);

    lost = true;
    expect(await controller.save()).toBe(false);
    controller.discard();
    await vi.waitFor(() =>
      expect(controller.getSnapshot().saved).toEqual(stored),
    );
    expect(controller.getSnapshot().draft).toEqual(stored);
    expect(controller.getSnapshot().changeCount).toBe(0);
  });

  it("applyToBoth leaves the save bar empty and keeps other edits", async () => {
    const features = createFakeFeaturesInterface();
    const controller = createDraftController(
      () => features.loadWallpapers(),
      (wallpapers, saved) => features.saveWallpapers(wallpapers, saved),
    );
    await controller.load();
    const draft = controller.getSnapshot().draft;
    if (!draft) throw new Error("not loaded");
    const first = draft.galleries[0];
    if (!first) throw new Error("no gallery");
    controller.setDraft({
      ...draft,
      galleries: draft.galleries.map((gallery) =>
        gallery.galleryKey === first.galleryKey
          ? { ...gallery, changeEveryMinutes: 1440 }
          : gallery,
      ),
    });

    const second = draft.galleries[1];
    if (!second) throw new Error("no second gallery");
    await features.removeWallpaperGallery(second.galleryKey);
    controller.applyToBoth((value) => ({
      ...value,
      galleries: value.galleries.filter(
        (gallery) => gallery.galleryKey !== second.galleryKey,
      ),
    }));

    const after = controller.getSnapshot();
    expect(after.draft?.galleries).toHaveLength(1);
    expect(after.changeCount).toBe(1);
  });
});
