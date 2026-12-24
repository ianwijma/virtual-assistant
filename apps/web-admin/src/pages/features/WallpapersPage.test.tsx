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
import { createFakeFeaturesInterface, type WallpaperGallery } from "./features";
import { countChanges } from "./useDraft";
import { usePictureUrls } from "./usePictureUrls";
import { WallpapersPage, withoutGallery } from "./WallpapersPage";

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

it("new pictures say Adding while the save runs, and stay when it fails", async () => {
  URL.createObjectURL = () => "blob:picture";
  URL.revokeObjectURL = () => {};
  let fail: () => void = () => {};
  const failing = new Promise<never>((_, reject) => {
    fail = () => reject(new Error("b.png was not added."));
  });
  const { container } = render(
    <HeemIconProvider>
      <WallpapersPage
        features={{
          ...createFakeFeaturesInterface(),
          saveWallpapers: (next, onUpload) => {
            const added = next.galleries[0]?.pictures.find((one) => one.file);
            onUpload?.(added?.pictureKey ?? "", 40);
            return failing;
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

  fail();
  await screen.findByText("b.png was not added.");
  expect(lines()).toEqual([]);
  expect(pictures()).toHaveLength(before + 2);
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
          saveWallpapers: async (next) => {
            await saving;
            return fake.saveWallpapers(next);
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
