// @vitest-environment jsdom

import { HeemIconProvider } from "@heem/assets/icons";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeAll, expect, it } from "vitest";
import { createFakeFeaturesInterface, type WallpaperGallery } from "./features";
import { countChanges } from "./useDraft";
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
