// @vitest-environment jsdom

import { HeemIconProvider } from "@heem/assets/icons";
import {
  cleanup,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeAll, expect, it, vi } from "vitest";
import { EmailPage } from "./EmailPage";
import { createFakeFeaturesInterface } from "./features";
import { PartialSaveError } from "./useDraft";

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

function show(features = createFakeFeaturesInterface()) {
  render(
    <HeemIconProvider>
      <EmailPage features={features} />
    </HeemIconProvider>,
  );
  return userEvent.setup();
}

const row = (address: string) =>
  screen.findByRole("button", { name: new RegExp(address) });

it("warns about a summary without a model, and about another account", async () => {
  const user = show();
  await user.click(await row("alex@home.example"));
  await user.click(await screen.findByRole("radio", { name: "With summary" }));
  screen.getByText(/No model for background work is set/);
  expect(screen.queryByText(/emails kept for it are deleted/)).toBeNull();

  await user.type(screen.getByLabelText(/^Login name/), "x");
  screen.getByText(/emails kept for it are deleted/);
  screen.getByText("Type the app password again.");
});

it("asks before another mailbox drops the changes", async () => {
  const user = show();
  await user.click(await row("alex@home.example"));
  const password = await screen.findByLabelText("App password");
  await user.type(password, "abcd");
  await user.click(await row("bills@home.example"));
  await user.click(await screen.findByRole("button", { name: "Stay" }));
  expect(screen.getByLabelText(/^App password/)).toHaveProperty(
    "value",
    "abcd",
  );
  // After a save the page no longer has what was typed.
  await user.click(screen.getByRole("button", { name: "Save" }));
  await waitFor(() =>
    expect(screen.getByLabelText("App password")).toHaveProperty("value", ""),
  );
});

it("asks before the model button leaves an unsaved household time", async () => {
  const open = vi.fn();
  render(
    <HeemIconProvider>
      <EmailPage
        features={createFakeFeaturesInterface()}
        onOpenAiProviders={open}
      />
    </HeemIconProvider>,
  );
  const user = userEvent.setup();
  await user.click(await screen.findByRole("combobox"));
  await user.click(await screen.findByRole("option", { name: "1 month" }));
  await user.click(screen.getByRole("button", { name: "Set a model" }));
  expect(open).not.toHaveBeenCalled();
  // The save bar has a Discard too.
  const sheet = within(await screen.findByRole("dialog"));
  await user.click(sheet.getByRole("button", { name: "Discard" }));
  expect(open).toHaveBeenCalledOnce();
});

it("a stored time that is not a choice is shown as it is", async () => {
  const fake = createFakeFeaturesInterface();
  await fake.saveHouseholdKeptDays(14);
  show(fake);
  const kept = await screen.findByRole("combobox");
  expect(kept.textContent).toContain("14 days");
  expect(screen.getAllByText("Kept 14 days")).toHaveLength(2);
});

it("a half-failed household time stays unsaved and the list shows what is stored", async () => {
  const fake = createFakeFeaturesInterface();
  const user = show({
    ...fake,
    async saveHouseholdKeptDays(keptForDays) {
      const now = await fake.loadMailboxes();
      const [family] = now.mailboxes;
      if (family) family.keptForDays = keptForDays;
      throw new PartialSaveError("Not saved: bills@home.example.", now);
    },
  });
  await user.click(await screen.findByRole("combobox"));
  await user.click(await screen.findByRole("option", { name: "1 month" }));
  await user.click(screen.getByRole("button", { name: "Save" }));
  await screen.findByText("Not saved: bills@home.example.");
  screen.getByText("Kept 1 month");
  screen.getByText("Kept 3 months");
  expect(screen.getByRole("combobox").textContent).toContain("1 month");
  screen.getByRole("button", { name: "Save" });
});
