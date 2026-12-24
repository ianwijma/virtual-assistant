// @vitest-environment jsdom

import { HeemIconProvider } from "@heem/assets/icons";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeAll, expect, it, vi } from "vitest";
import { ClipboardPage } from "./ClipboardPage";
import { createFakeFeaturesInterface } from "./features";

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

it("a save that another admin turned into a shortening warns first", async () => {
  const fake = createFakeFeaturesInterface();
  const stored = await fake.loadClipboard();
  await fake.saveClipboard({ ...stored, historyLimit: "one_month" });
  const saveClipboard = vi.fn(fake.saveClipboard);
  const user = userEvent.setup();
  render(
    <HeemIconProvider>
      <ClipboardPage features={{ ...fake, saveClipboard }} />
    </HeemIconProvider>,
  );
  await user.click(await screen.findByRole("combobox"));
  await user.click(await screen.findByRole("option", { name: "One year" }));
  expect(screen.queryByText(/removes everything older/)).toBeNull();

  // Another admin keeps the history for ever before this one saves.
  await fake.saveClipboard({ ...stored, historyLimit: "forever" });
  await user.click(screen.getByRole("button", { name: "Save" }));
  await screen.findByText(/removes everything older than one year/);
  expect(saveClipboard).not.toHaveBeenCalled();

  await user.click(screen.getByRole("button", { name: "Save" }));
  await waitFor(() =>
    expect(screen.queryByRole("button", { name: "Save" })).toBeNull(),
  );
  expect((await fake.loadClipboard()).historyLimit).toBe("one_year");
});
