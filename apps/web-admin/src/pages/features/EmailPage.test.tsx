// @vitest-environment jsdom

import { HeemIconProvider } from "@heem/assets/icons";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeAll, expect, it, vi } from "vitest";
import { keepTyped, keptFormAfter } from "../../typed/keptTyped";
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

afterEach(() => {
  cleanup();
  sessionStorage.clear();
});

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

it("asks for an app password again that the browser threw away with the page", async () => {
  const { mailboxes } = await createFakeFeaturesInterface().loadMailboxes();
  const alex = mailboxes.find((one) => one.emailAddress.startsWith("alex@"));
  keepTyped(`features/email/${alex?.mailboxKey}`, {
    fields: {},
    secretTyped: true,
  });
  show();
  await screen.findByText("Type the app password again.");
  expect(screen.getByRole("heading", { level: 1 }).textContent).toBe(
    "alex@home.example",
  );
});

it("tries a new Gmail mailbox, says what is wrong, and saves it when it works", async () => {
  const fake = createFakeFeaturesInterface();
  const saveMailbox = vi.fn(fake.saveMailbox);
  const tryMailSignIn = vi.fn(fake.tryMailSignIn);
  tryMailSignIn.mockResolvedValueOnce("refused");
  const user = show({ ...fake, saveMailbox, tryMailSignIn });
  await user.click(
    await screen.findByRole("button", { name: "Add a mailbox" }),
  );
  await user.click(await screen.findByRole("button", { name: "Use Gmail" }));
  screen.getByRole("region", { name: "Gmail app password" });
  expect(screen.queryByLabelText("Server")).toBeNull();
  expect(screen.queryByLabelText("Login name")).toBeNull();
  await user.type(screen.getByLabelText("Gmail address"), "ada@gmail.com");
  const password = screen.getByLabelText("App password");
  await user.type(password, "my own password");
  expect(screen.queryByRole("button", { name: /^Save/ })).toBeNull();
  const connect = screen.getByRole("button", { name: "Connect" });
  await user.click(connect);
  await screen.findByText(/This looks like your own password/);
  expect(saveMailbox).not.toHaveBeenCalled();

  await user.clear(password);
  await user.type(password, "abcd efgh ijkl mnop");
  await user.click(connect);
  await screen.findByText("Connected");
  expect(saveMailbox.mock.calls[0]?.[0]).toMatchObject({
    emailAddress: "ada@gmail.com",
    loginName: "ada@gmail.com",
    imapHost: "imap.gmail.com",
    imapPort: 993,
    smtpHost: "smtp.gmail.com",
    smtpPort: 465,
    smtpSecurity: "tls",
    newAppPassword: "abcdefghijklmnop",
  });
});

it("locks a new Gmail mailbox while it is tried, also a choice that is open", async () => {
  const fake = createFakeFeaturesInterface();
  const saveMailbox = vi.fn(fake.saveMailbox);
  let answer: (outcome: "works") => void = () => {};
  const tryMailSignIn = () =>
    new Promise<"works">((resolve) => {
      answer = resolve;
    });
  const user = show({ ...fake, saveMailbox, tryMailSignIn });
  await user.click(
    await screen.findByRole("button", { name: "Add a mailbox" }),
  );
  await user.click(await screen.findByRole("button", { name: "Use Gmail" }));
  await user.type(screen.getByLabelText("Gmail address"), "ada@gmail.com");
  await user.type(screen.getByLabelText("App password"), "abcdefghijklmnop");
  const owner = screen.getByRole("combobox", { name: "Belongs to" });
  await user.click(owner);
  const [, someone] = await screen.findAllByRole("option");
  // Pressed without closing the list first, as a script or a fast finger does.
  fireEvent.click(screen.getByRole("button", { name: "Connect" }));
  await waitFor(() => expect(owner.matches(":disabled")).toBe(true));
  fireEvent.click(someone as HTMLElement);
  for (const locked of [
    screen.getByLabelText("Gmail address"),
    screen.getByLabelText("App password"),
    screen.getByRole("button", { name: "Use another mail account" }),
  ]) {
    expect(locked.matches(":disabled")).toBe(true);
  }
  expect(owner.textContent).toContain("Household");
  answer("works");
  await screen.findByText("Connected");
  expect(saveMailbox.mock.calls[0]?.[0].ownerPersonId).toBeNull();
  expect(owner.textContent).toContain("Household");
});

it("goes back from Gmail to another provider, and keeps what was typed", async () => {
  const user = show();
  await user.click(
    await screen.findByRole("button", { name: "Add a mailbox" }),
  );
  await user.type(
    await screen.findByLabelText("Email address"),
    "ada@home.example",
  );
  const [imap, smtp] = screen.getAllByLabelText("Server");
  const [, smtpPort] = screen.getAllByLabelText("Port");
  await user.type(imap as HTMLElement, "imap.home.example");
  await user.type(smtp as HTMLElement, "smtp.home.example");
  await user.clear(smtpPort as HTMLElement);
  await user.type(smtpPort as HTMLElement, "587");
  await user.click(screen.getByRole("radio", { name: "STARTTLS" }));
  await user.click(screen.getByRole("button", { name: "Use Gmail" }));
  screen.getByLabelText("Gmail address");
  await user.click(
    screen.getByRole("button", { name: "Use another mail account" }),
  );
  for (const typed of [
    "ada@home.example",
    "imap.home.example",
    "smtp.home.example",
    "587",
  ])
    screen.getByDisplayValue(typed);
  expect(
    screen
      .getByRole("radio", { name: "STARTTLS" })
      .getAttribute("aria-checked"),
  ).toBe("true");
  screen.getByRole("button", { name: "Use Gmail" });
});

it("opens as usual when the mailbox with unsaved changes was removed", async () => {
  keepTyped("features/email/gone", {
    fields: { loginName: "x" },
    secretTyped: false,
  });
  show();
  await waitFor(() => expect(keptFormAfter("features/email/")).toBeUndefined());
  await row("alex@home.example");
  expect(screen.queryByText(/did not find this mailbox/)).toBeNull();
});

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

it("warns about a summary when the model's provider is not set up", async () => {
  const fake = createFakeFeaturesInterface();
  const user = show({
    ...fake,
    loadMailboxes: async () => ({
      ...(await fake.loadMailboxes()),
      backgroundModel: {
        providerTitle: "OpenRouter",
        modelName: "google/gemini-2.5-flash",
        providerAskable: false,
      },
    }),
  });
  await user.click(await row("alex@home.example"));
  await user.click(await screen.findByRole("radio", { name: "With summary" }));
  screen.getByText(
    "The model for background work cannot be used now, so only the subject is shown.",
  );
});

const choose = async (
  user: ReturnType<typeof userEvent.setup>,
  time: string,
) => {
  await user.click(
    await screen.findByRole("combobox", { name: /Keep emails/ }),
  );
  await user.click(await screen.findByRole("option", { name: time }));
};

it("warns before a shorter kept time removes emails", async () => {
  const user = show();
  await choose(user, "1 month");
  screen.getByText(/longer than 1 month, in all household mailboxes/);
  await user.click(screen.getByRole("button", { name: "Discard" }));

  await user.click(await row("alex@home.example"));
  await choose(user, "1 month");
  expect(screen.queryByText(/Saving removes the emails/)).toBeNull();
  await choose(user, "1 day");
  screen.getByText(/longer than 1 day\. They stay in the mailbox/);
  // Another mailbox deletes all of them: only that warning is left.
  await user.type(screen.getByLabelText(/^Login name/), "x");
  expect(screen.queryByText(/Saving removes the emails/)).toBeNull();
});

it("shows the warning first when another admin made the time longer", async () => {
  const fake = createFakeFeaturesInterface();
  const user = show(fake);
  await user.click(await row("alex@home.example"));
  await choose(user, "1 month");
  const alex = (await fake.loadMailboxes()).mailboxes[2];
  if (!alex) throw new Error("no mailbox");
  await fake.saveMailbox({ ...alex, keptForDays: 90, newAppPassword: "" });

  await user.click(screen.getByRole("button", { name: "Save" }));
  await screen.findByText(/Someone else changed this/);
  screen.getByText(/longer than 1 month\. They stay in the mailbox/);
  expect((await fake.loadMailboxes()).mailboxes[2]?.keptForDays).toBe(90);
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
