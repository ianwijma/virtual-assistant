// @vitest-environment jsdom

import { HeemIconProvider } from "@heem/assets/icons";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeAll, expect, it, vi } from "vitest";
import { BackupsPage } from "./BackupsPage";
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

/** A promise and the call that resolves it. */
function gate() {
  let open: () => void = () => {};
  const closed = new Promise<void>((resolve) => {
    open = resolve;
  });
  return { closed, open: () => open() };
}

function show(features: ReturnType<typeof createFakeFeaturesInterface>) {
  render(
    <HeemIconProvider>
      <BackupsPage features={features} />
    </HeemIconProvider>,
  );
  return userEvent.setup();
}

async function confirmRemoval(
  user: ReturnType<typeof userEvent.setup>,
  day: string,
) {
  const title = new RegExp(`^Remove the copy of ${day}`);
  await user.click(await screen.findByRole("button", { name: title }));
  await user.type(screen.getByLabelText(/to confirm/), "Remove");
  return screen.getByRole("button", { name: title });
}

it("copies removed during a save leave no unsaved change", async () => {
  const fake = createFakeFeaturesInterface();
  const saving = gate();
  const user = show({
    ...fake,
    // As on the server, a save stores the period only.
    saveBackups: async ({ autoRemoveAfterDays }) => {
      await saving.closed;
      const stored = await fake.loadBackups();
      return fake.saveBackups({ ...stored, autoRemoveAfterDays });
    },
  });
  await user.click(await screen.findByRole("combobox"));
  await user.click(
    await screen.findByRole("option", { name: "After 180 days" }),
  );
  await user.click(screen.getByRole("button", { name: "Save" }));

  await user.click(await confirmRemoval(user, "2026-11-14"));
  await waitFor(() => expect(screen.queryByText(/2026-11-14/)).toBeNull());
  // Another admin removes a second copy before the save reloads the list.
  await fake.removeBackupCopy("copy-2");
  saving.open();

  await waitFor(() => expect(screen.queryByText(/2026-10-02/)).toBeNull());
  await waitFor(() =>
    expect(screen.queryByRole("button", { name: "Save" })).toBeNull(),
  );
});

it("a second click while a removal runs does nothing", async () => {
  const fake = createFakeFeaturesInterface();
  const removal = gate();
  const removeBackupCopy = vi.fn(async (copyKey: string) => {
    await removal.closed;
    return fake.removeBackupCopy(copyKey);
  });
  const user = show({ ...fake, removeBackupCopy });

  await user.dblClick(await confirmRemoval(user, "2026-11-14"));
  expect(removeBackupCopy).toHaveBeenCalledTimes(1);
  removal.open();
  await waitFor(() => expect(screen.queryByText(/2026-11-14/)).toBeNull());
});

it("a removal that works takes the refusal of an earlier one away", async () => {
  const fake = createFakeFeaturesInterface();
  const removeBackupCopy = vi
    .fn(fake.removeBackupCopy)
    .mockRejectedValueOnce(new Error("The server refused this: no such copy."));
  const user = show({ ...fake, removeBackupCopy });

  await user.click(await confirmRemoval(user, "2026-11-14"));
  await screen.findByText(/no such copy/);
  await user.click(await confirmRemoval(user, "2026-10-02"));
  await waitFor(() => expect(screen.queryByText(/2026-10-02/)).toBeNull());
  expect(screen.queryByText(/no such copy/)).toBeNull();
});
