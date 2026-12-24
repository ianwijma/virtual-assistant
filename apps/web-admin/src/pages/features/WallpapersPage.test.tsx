// @vitest-environment jsdom

import { HeemIconProvider } from "@heem/assets/icons";
import {
  act,
  cleanup,
  fireEvent,
  render,
  renderHook,
  screen,
  waitFor,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeAll, expect, it, vi } from "vitest";
import type { DraftActions } from "./FeaturePage";
import { createFakeFeaturesInterface, type WallpaperGallery } from "./features";
import { countChanges } from "./useDraft";
import { usePictureUrls } from "./usePictureUrls";
import { WallpapersPage } from "./WallpapersPage";
import { inOrder, withoutGallery } from "./wallpaperEdits";

// jsdom has no matchMedia and no ResizeObserver; the rows and the menu ask.
beforeAll(() => {
  window.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
  window.matchMedia = (query: string) =>
    ({
      matches: false,
      media: query,
      addEventListener: () => {},
      removeEventListener: () => {},
    }) as unknown as MediaQueryList;
});

afterEach(cleanup);

const gallery = (
  galleryKey: string,
  deviceKeys: string[],
  allHouseholdDevices = false,
): WallpaperGallery => ({
  galleryKey,
  name: galleryKey,
  pictures: [],
  deviceKeys,
  allHouseholdDevices,
  changeEveryMinutes: 5,
  membersMayAdd: false,
});

it("a removed gallery gives back what was moved to it and not saved", () => {
  const householdDevices = ["d1", "d2", "d3"].map((deviceKey) => ({
    deviceKey,
    deviceName: deviceKey,
  }));
  const saved = {
    householdDevices,
    galleries: [gallery("a", ["d1", "d2"], true), gallery("b", ["d3"])],
  };
  // d1 and all household devices moved to b, and a has a new name.
  const draft = {
    householdDevices,
    galleries: [
      { ...gallery("a", ["d2"]), name: "Trips" },
      gallery("b", ["d1", "d3"], true),
    ],
  };
  const left = withoutGallery(draft, saved, "b");
  expect(left.galleries).toEqual([
    { ...gallery("a", ["d1", "d2"], true), name: "Trips" },
  ]);
  // Only the new name is left to save.
  expect(countChanges(withoutGallery(saved, saved, "b"), left)).toBe(1);
});

it("new pictures say Adding while the save runs; one that fails offers Try again", async () => {
  URL.createObjectURL = () => "blob:picture";
  URL.revokeObjectURL = () => {};
  let fail: () => void = () => {};
  let saves = 0;
  const { container } = render(
    <HeemIconProvider>
      <WallpapersPage
        features={{
          ...createFakeFeaturesInterface(),
          saveWallpapers: (next, _base, onUpload) => {
            saves += 1;
            const added = next.galleries[0]?.pictures.find((one) => one.file);
            const key = added?.pictureKey ?? "";
            onUpload?.(key, 40);
            return new Promise((_, reject) => {
              fail = () => {
                onUpload?.(key, "failed");
                reject(new Error("a.png was not added."));
              };
            });
          },
        }}
      />
    </HeemIconProvider>,
  );
  const user = userEvent.setup();
  const pictures = () => screen.getAllByRole("group", { name: /^Picture \d$/ });
  const lines = () =>
    screen
      .queryAllByRole("progressbar", { name: "Adding the picture" })
      .map((line) => line.getAttribute("aria-valuenow"));
  await screen.findByRole("switch", { name: "Members may add pictures" });
  const before = pictures().length;

  const files = container.querySelector<HTMLInputElement>('input[type="file"]');
  if (!files) throw new Error("no file input");
  await user.upload(
    files,
    ["a.png", "b.png"].map(
      (name) => new File(["x"], name, { type: "image/png" }),
    ),
  );
  expect(pictures()).toHaveLength(before + 2);
  expect(lines()).toEqual([]);

  await user.click(screen.getByRole("button", { name: "Save" }));
  // One goes up, the other waits with an empty line.
  expect(lines()).toEqual(["40", "0"]);
  expect(pictures()).toHaveLength(before);

  // The one that failed says so; the one that waited is an ordinary picture.
  fail();
  await screen.findByText("a.png was not added.");
  expect(lines()).toEqual([]);
  expect(screen.getAllByText("Could not add it")).toHaveLength(1);
  expect(pictures()).toHaveLength(before + 1);

  // Try again saves the draft once more.
  await user.click(screen.getByText("Try again"));
  await waitFor(() => expect(lines()).toEqual(["40", "0"]));
  expect(saves).toBe(2);
  expect(screen.queryByText("Could not add it")).toBeNull();

  // Discard takes both away.
  fail();
  await screen.findByText("Could not add it");
  await user.click(screen.getByRole("button", { name: "Discard" }));
  expect(screen.queryByText("Could not add it")).toBeNull();
  expect(pictures()).toHaveLength(before);
});

it("a picture that could not be read is tried again, a few times only", async () => {
  vi.useFakeTimers();
  URL.createObjectURL = () => "blob:picture";
  URL.revokeObjectURL = () => {};
  const picture = { pictureKey: "p1" };
  const kept = new Set(["p1"]);
  const later = () => act(() => vi.advanceTimersByTimeAsync(60_000));
  // As on HTTP 503: no file, the first time.
  const read = vi
    .fn<() => Promise<Blob | undefined>>()
    .mockResolvedValueOnce(undefined)
    .mockResolvedValue(new Blob(["x"]));
  const passing = renderHook(() => usePictureUrls([picture], kept, read));
  await later();
  expect(passing.result.current(picture)).toBe("blob:picture");
  expect(read).toHaveBeenCalledTimes(2);

  const never = vi.fn(async () => undefined);
  renderHook(() => usePictureUrls([picture], kept, never));
  for (let at = 0; at < 6; at += 1) await later();
  expect(never).toHaveBeenCalledTimes(4);
  vi.useRealTimers();
});

it("Space and the arrows move a picture, Escape puts it back, and it is one change", async () => {
  const fake = createFakeFeaturesInterface();
  const saveWallpapers = vi.fn(fake.saveWallpapers);
  render(
    <HeemIconProvider>
      <WallpapersPage features={{ ...fake, saveWallpapers }} />
    </HeemIconProvider>,
  );
  const user = userEvent.setup();
  const [first] = await screen.findAllByRole("group", { name: /^Picture \d$/ });
  if (!first) throw new Error("no picture");
  const before = (await fake.loadWallpapers()).galleries[0]?.pictures.map(
    (one) => one.pictureKey,
  );
  const count = before?.length ?? 0;

  first.focus();
  await user.keyboard(" ");
  expect(screen.getByText(/^Picture 1 picked up/)).toBeTruthy();
  await user.keyboard("{ArrowRight}");
  expect(screen.getByText(`Place 2 of ${count}.`)).toBeTruthy();
  await user.keyboard("{Escape}");
  expect(screen.getByText(/^Cancelled\./)).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Save" })).toBeNull();

  await user.keyboard(" {ArrowRight} ");
  expect(screen.getByText("1 change")).toBeTruthy();
  // The focus stays on the picture that moved.
  expect(document.activeElement?.getAttribute("aria-label")).toBe("Picture 2");
  await user.click(screen.getByRole("button", { name: "Discard" }));
  expect(screen.queryByRole("button", { name: "Save" })).toBeNull();

  first.focus();
  await user.keyboard(" {ArrowRight} ");
  await user.click(screen.getByRole("button", { name: "Save" }));
  const [sent] = saveWallpapers.mock.calls[0] ?? [];
  expect(sent?.galleries[0]?.pictures.map((one) => one.pictureKey)).toEqual([
    before?.[1],
    before?.[0],
    ...(before?.slice(2) ?? []),
  ]);
});

it("a drag whose mouse button came up unseen is cancelled", async () => {
  render(
    <HeemIconProvider>
      <WallpapersPage features={createFakeFeaturesInterface()} />
    </HeemIconProvider>,
  );
  const [first] = await screen.findAllByRole("group", { name: /^Picture \d$/ });
  if (!first) throw new Error("no picture");
  const mouse = { pointerId: 1, pointerType: "mouse", isPrimary: true };

  fireEvent.pointerDown(first, { ...mouse, button: 0 });
  fireEvent.pointerMove(window, { ...mouse, buttons: 1, clientX: 20 });
  fireEvent.pointerMove(window, { ...mouse, buttons: 0, clientX: 30 });
  expect(screen.getByText(/^Cancelled\./)).toBeTruthy();
});

it("a new order leaves a picture that is not shown where it is", () => {
  const pictures = ["1", "failed", "2", "3"].map((pictureKey) => ({
    pictureKey,
  }));
  expect(
    inOrder(pictures, ["3", "1", "2"]).map((one) => one.pictureKey),
  ).toEqual(["3", "failed", "1", "2"]);
});

it("saving to leave waits for a gallery's removal that is on its way", async () => {
  const fake = createFakeFeaturesInterface();
  let finish: () => void = () => {};
  const removing = new Promise<void>((resolve) => {
    finish = resolve;
  });
  const saveWallpapers = vi.fn(fake.saveWallpapers);
  let leaving: DraftActions | undefined;
  render(
    <HeemIconProvider>
      <WallpapersPage
        features={{
          ...fake,
          saveWallpapers,
          removeWallpaperGallery: async (galleryKey) => {
            await removing;
            return fake.removeWallpaperGallery(galleryKey);
          },
        }}
        onUnsavedChanges={(_count, actions) => {
          leaving = actions;
        }}
      />
    </HeemIconProvider>,
  );
  const user = userEvent.setup();
  const press = async (name: RegExp) =>
    user.click(await screen.findByRole("button", { name }));
  await press(/^Remove gallery/);
  await user.type(screen.getByLabelText(/to confirm/), "Remove");
  await press(/^Remove gallery/);
  await press(/^Calm colours/);
  await user.click(
    screen.getByRole("switch", { name: "Members may add pictures" }),
  );

  const left = leaving?.saveToLeave();
  await act(async () => {});
  expect(saveWallpapers).not.toHaveBeenCalled();
  finish();
  await act(async () => expect(await left).toBe(true));
  const [stored] = saveWallpapers.mock.calls[0] ?? [];
  expect(stored?.galleries.map((one) => one.name)).toEqual(["Calm colours"]);
});

it("saving to leave stops, with the reason, when the removal it waits for fails", async () => {
  const fake = createFakeFeaturesInterface();
  let fail: (error: Error) => void = () => {};
  const removing = new Promise<never>((_resolve, reject) => {
    fail = reject;
  });
  const saveWallpapers = vi.fn(fake.saveWallpapers);
  let leaving: DraftActions | undefined;
  render(
    <HeemIconProvider>
      <WallpapersPage
        features={{
          ...fake,
          saveWallpapers,
          removeWallpaperGallery: () => removing,
        }}
        onUnsavedChanges={(_count, actions) => {
          leaving = actions;
        }}
      />
    </HeemIconProvider>,
  );
  const user = userEvent.setup();
  const press = async (name: RegExp) =>
    user.click(await screen.findByRole("button", { name }));
  await press(/^Remove gallery/);
  await user.type(screen.getByLabelText(/to confirm/), "Remove");
  await press(/^Remove gallery/);
  await press(/^Calm colours/);
  await user.click(
    screen.getByRole("switch", { name: "Members may add pictures" }),
  );

  const left = leaving?.saveToLeave();
  fail(new Error("The gallery was not removed."));
  await act(async () => expect(await left).toBe(false));
  expect(saveWallpapers).not.toHaveBeenCalled();
  expect(screen.getByText("The gallery was not removed.")).toBeTruthy();
});

it("no picture is removed while a save runs", async () => {
  const fake = createFakeFeaturesInterface();
  let finish: () => void = () => {};
  const saving = new Promise<void>((resolve) => {
    finish = resolve;
  });
  render(
    <HeemIconProvider>
      <WallpapersPage
        features={{
          ...fake,
          saveWallpapers: async (next, base) => {
            await saving;
            return fake.saveWallpapers(next, base);
          },
        }}
      />
    </HeemIconProvider>,
  );
  const user = userEvent.setup();
  const pictures = () => screen.getAllByRole("group", { name: /^Picture \d$/ });

  await user.click(
    await screen.findByRole("switch", { name: "Members may add pictures" }),
  );
  const before = pictures().length;
  await user.click(screen.getByRole("button", { name: "Save" }));
  // The tile is a focusable box, which the disabled fieldset does not stop.
  const [first] = pictures();
  if (!first) throw new Error("no picture");
  fireEvent.keyDown(first, { key: "Delete" });
  expect(pictures()).toHaveLength(before);

  finish();
  await waitFor(() =>
    expect(screen.queryByRole("button", { name: "Save" })).toBeNull(),
  );
  // With the save done, the same key removes it.
  const [again] = pictures();
  if (!again) throw new Error("no picture");
  fireEvent.keyDown(again, { key: "Delete" });
  expect(pictures()).toHaveLength(before - 1);
});
