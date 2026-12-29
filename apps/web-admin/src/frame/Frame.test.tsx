// @vitest-environment jsdom

import type { Bridge } from "@heem/bridge";
import { ReducedMotionProvider } from "@heem/ui";
import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { Frame } from "./Frame";

// How the fake server answers a save of a person's routing: when, and how.
const server = vi.hoisted(() => ({
  refuses: false,
  reply: Promise.resolve(),
}));

vi.mock("../pages/features", async (importOriginal) => {
  const real = await importOriginal<typeof import("../pages/features")>();
  return {
    ...real,
    createFakeFeaturesInterface: () => {
      const features = real.createFakeFeaturesInterface();
      const save = features.saveRouting.bind(features);
      features.saveRouting = async (email, routing, base) => {
        await server.reply;
        if (server.refuses) throw new Error("The server said no.");
        return save(email, routing, base);
      };
      return features;
    },
  };
});

let onPhone = false;
let inNarrowWindow = false;

afterEach(() => {
  cleanup();
  sessionStorage.clear();
  onPhone = false;
  inNarrowWindow = false;
});

// jsdom has no matchMedia or ResizeObserver; the components ask for them.
beforeAll(() => {
  window.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
  window.matchMedia = (query: string) =>
    ({
      matches:
        (onPhone && query === "(max-width: 599px)") ||
        (inNarrowWindow && query.includes("(max-width: 1000px)")),
      media: query,
      addEventListener: () => {},
      removeEventListener: () => {},
    }) as unknown as MediaQueryList;
});

// In a test the frame runs on the fakes, so the bridge is never asked.
const bridge = {
  request: () => new Promise(() => {}),
  on: () => () => {},
  send: () => {},
} as unknown as Bridge;

const leaveSheet = () => screen.queryByText("Save your changes?");
const press = (name: string | RegExp) =>
  userEvent.click(screen.getByRole("button", { name }));

// The save bar has a Save and a Discard too: the sheet's come last.
const pressOnSheet = (name: string) =>
  userEvent.click(
    screen.getAllByRole("button", { name }).at(-1) as HTMLElement,
  );

// jsdom has no styles, so the hidden column's Back is found too: the level on
// screen is the one without the class "hidden" above it.
const pressBack = () =>
  userEvent.click(
    screen
      .getAllByRole("button", { name: "Back" })
      .find((one) => one.closest(".hidden") === null) as HTMLElement,
  );

const heading = () => screen.getByRole("heading", { level: 2 }).textContent;

/** Holds the server's answers back until the returned function is called. */
function holdReply() {
  let release = () => {};
  server.reply = new Promise((resolve) => {
    release = resolve;
  });
  return () => act(async () => release());
}

async function changedNotifications() {
  render(
    <ReducedMotionProvider reduced>
      <Frame bridge={bridge} opened={{ householdName: "Home" }} />
    </ReducedMotionProvider>,
  );
  // On a phone the panel opens on the list, one level under the destinations.
  if (onPhone) await pressBack();
  await press(/^Notifications/);
  await userEvent.click(
    await screen.findByRole("button", { name: "Add a rule" }),
  );
  await press("Done");
}

/** Takes the rule that was added last away again. */
async function removeLastRule() {
  await userEvent.click(
    screen
      .getAllByRole("button", { name: /^Everything → / })
      .at(-1) as HTMLElement,
  );
  await press("Remove");
}

test("Discard on the leave sheet goes on", async () => {
  server.refuses = false;
  await changedNotifications();
  await press(/^Timers/);
  expect(leaveSheet()).not.toBeNull();
  await pressOnSheet("Discard");
  expect(screen.getByRole("heading", { level: 2 }).textContent).toBe("Timers");
  // Nothing stays "changed" for the next page.
  await press(/^Lists/);
  expect(screen.getByRole("heading", { level: 2 }).textContent).toBe("Lists");
});

test("a link that opens in this tab goes to its page, and unsaved changes ask first", async () => {
  server.refuses = false;
  await changedNotifications();
  window.location.hash = "admin_link=abc&page=feedback";
  await waitFor(() => expect(leaveSheet()).not.toBeNull());
  expect(window.location.href).not.toContain("abc");
  await pressOnSheet("Discard");
  // The page has other headings of this level.
  await screen.findByRole("heading", { level: 2, name: "Feedback" });
  expect(leaveSheet()).toBeNull();
  expect(window.location.pathname).toBe("/feedback");
});

const path = () => window.location.pathname;
const goBack = () => act(async () => history.back());

test("every page and what is open on it has an address, and Back follows", async () => {
  showFrame();
  await press(/^AI tools/);
  expect(path()).toBe("/ai-tools");
  await press(/^Assistants/);
  await userEvent.click(await screen.findByRole("button", { name: /Heem/ }));
  const assistant = path();
  expect(assistant).toMatch(/^\/assistants\/.+/);
  await press(/^Requests/);
  await userEvent.click(await screen.findByRole("button", { name: /sam/ }));
  expect(path()).toBe("/requests/1");
  await screen.findByRole("heading", { level: 1, name: /^sam, / });

  await goBack();
  await waitFor(() => expect(path()).toBe("/requests"));
  await screen.findByRole("heading", { level: 1, name: "Requests" });
  await goBack();
  await waitFor(() => expect(path()).toBe(assistant));
  await screen.findByLabelText(/^Personality/);
  await act(async () => history.go(-2));
  await waitFor(() => expect(path()).toBe("/ai-tools"));
  await act(async () => history.forward());
  await waitFor(() => expect(path()).toBe("/assistants"));
  expect(heading()).toBe("Assistants");
});

test("Back asks first when something is unsaved, and Stay keeps the address", async () => {
  server.refuses = false;
  showFrame();
  await press(/^Timers/);
  await press(/^Notifications/);
  await userEvent.click(
    await screen.findByRole("button", { name: "Add a rule" }),
  );
  await press("Done");
  await goBack();
  await waitFor(() => expect(leaveSheet()).not.toBeNull());
  await waitFor(() => expect(path()).toBe("/notifications"));
  await pressOnSheet("Stay");
  expect(heading()).toBe("Notifications");

  await goBack();
  await waitFor(() => expect(leaveSheet()).not.toBeNull());
  await waitFor(() => expect(path()).toBe("/notifications"));
  await pressOnSheet("Discard");
  await waitFor(() => expect(heading()).toBe("Timers"));
  expect(path()).toBe("/timers");
  expect(leaveSheet()).toBeNull();
});

test("Back and a reload ask about a secret that is typed in the Vault", async () => {
  showFrame();
  await press(/^Timers/);
  await press(/^Vault/);
  const asksToStay = () =>
    !window.dispatchEvent(new Event("beforeunload", { cancelable: true }));
  await press("Add a secret");
  expect(asksToStay()).toBe(false);
  await userEvent.type(screen.getByLabelText("Value"), "s3cret");
  expect(asksToStay()).toBe(true);

  await goBack();
  await waitFor(() => expect(leaveSheet()).not.toBeNull());
  await pressOnSheet("Stay");
  await waitFor(() => expect(path()).toBe("/vault"));
  expect(screen.getByLabelText<HTMLInputElement>("Value").value).toBe("s3cret");

  await goBack();
  await waitFor(() => expect(leaveSheet()).not.toBeNull());
  await pressOnSheet("Discard");
  await waitFor(() => expect(path()).toBe("/timers"));
  expect(asksToStay()).toBe(false);
});

test("the panel opens at the place in the address", async () => {
  render(
    <ReducedMotionProvider reduced>
      <Frame
        bridge={bridge}
        opened={{
          householdName: "Home",
          place: { page: "feedback", item: "gone" },
        }}
      />
    </ReducedMotionProvider>,
  );
  await screen.findByText("That report is not waiting any more.");
  expect(path()).toBe("/feedback/gone");
  // No other report stands in its place, with buttons that work.
  expect(screen.queryByText("Mark as reported")).toBeNull();
});

test("a member at an admin's address lands on their own page", () => {
  render(
    <ReducedMotionProvider reduced>
      <Frame
        bridge={bridge}
        opened={{
          householdName: "Home",
          role: "member",
          place: { page: "people", item: "p2" },
        }}
      />
    </ReducedMotionProvider>,
  );
  expect(path()).toBe("/profile");
});

test("on a phone, a discarded assistant and provider key are not kept", async () => {
  onPhone = true;
  render(
    <ReducedMotionProvider reduced>
      <Frame bridge={bridge} opened={{ householdName: "Home" }} />
    </ReducedMotionProvider>,
  );
  const kept = () => sessionStorage.getItem("heem.typed");

  await pressBack();
  await press(/^Assistants/);
  await userEvent.click(await screen.findByRole("button", { name: /Heem/ }));
  await userEvent.type(await screen.findByLabelText(/^Personality/), "Kind");
  expect(kept()).toContain("Kind");
  await pressBack();
  await pressOnSheet("Discard");
  expect(kept()).toBeNull();
  // The page that stays mounted has started again too.
  await waitFor(() =>
    expect(
      (screen.getByLabelText(/^Personality/) as HTMLTextAreaElement).value,
    ).not.toContain("Kind"),
  );

  await pressBack();
  await press(/^AI providers/);
  await press(/^OpenRouter/);
  await userEvent.type(screen.getByLabelText("Key"), "sk-or");
  expect(kept()).toContain("keyTyped");
  await pressBack();
  await pressOnSheet("Discard");
  expect(kept()).toBeNull();
});

test("a failed Save stays, a good Save goes on", async () => {
  server.refuses = true;
  await changedNotifications();
  await press(/^Timers/);
  await pressOnSheet("Save");
  await screen.findByText("The server said no.");
  expect(screen.getByRole("heading", { level: 2 }).textContent).toBe(
    "Notifications",
  );

  server.refuses = false;
  await press(/^Timers/);
  expect(leaveSheet()).not.toBeNull();
  await pressOnSheet("Save");
  await waitFor(() =>
    expect(screen.getByRole("heading", { level: 2 }).textContent).toBe(
      "Timers",
    ),
  );
});

test("an edit undone while the Save is pending stays", async () => {
  server.refuses = false;
  const reply = holdReply();
  await changedNotifications();
  await press(/^Timers/);
  await pressOnSheet("Save");
  await removeLastRule();
  // Nothing goes on before the server has replied.
  expect(heading()).toBe("Notifications");
  await reply();
  expect(heading()).toBe("Notifications");
});

test("the sheet's Save waits for a save that already runs", async () => {
  server.refuses = false;
  const reply = holdReply();
  await changedNotifications();
  await press("Save");
  await press(/^Timers/);
  await pressOnSheet("Save");
  expect(heading()).toBe("Notifications");
  await reply();
  expect(heading()).toBe("Timers");
});

test("on a phone, Discard while a save runs leaves nothing changed", async () => {
  server.refuses = false;
  onPhone = true;
  const reply = holdReply();
  await changedNotifications();
  await press("Save");
  await pressBack();
  await pressOnSheet("Discard");
  // The page stays until the server has replied.
  expect(screen.queryByRole("button", { name: /^Timers/ })).toBeNull();
  await reply();
  await press(/^Timers/);
  expect(leaveSheet()).toBeNull();
  expect(heading()).toBe("Timers");
});

test("on a phone, the sheet never opens inside the hidden page", async () => {
  server.refuses = false;
  onPhone = true;
  const reply = holdReply();
  await changedNotifications();
  await press("Save");
  // Undone while the save runs: nothing is unsaved until the server replies.
  await removeLastRule();
  await pressBack();
  await reply();
  await press(/^Timers/);
  expect(leaveSheet()?.closest(".hidden")).toBeNull();
  await pressOnSheet("Discard");
  expect(heading()).toBe("Timers");
});

const showFrame = () =>
  render(
    <ReducedMotionProvider reduced>
      <Frame bridge={bridge} opened={{ householdName: "Home" }} />
    </ReducedMotionProvider>,
  );

const password = () => screen.getByLabelText<HTMLInputElement>(/^App password/);

/** The Email page with a typed, unsaved password in one mailbox. */
async function changedMailbox() {
  showFrame();
  if (onPhone) await pressBack();
  await press(/^Email/);
  await userEvent.click(
    await screen.findByRole("button", { name: /alex@home\.example/ }),
  );
  await userEvent.type(await screen.findByLabelText("App password"), "abcd");
}

/** The page before a mailbox is chosen. */
const emailOverview = () => screen.findByText("Household mailboxes");

test("pressing Email again asks once before it leaves a changed mailbox", async () => {
  await changedMailbox();
  await press(/^Email/);
  expect(screen.getAllByText("Save your changes?")).toHaveLength(1);
  await pressOnSheet("Stay");
  expect(password().value).toBe("abcd");
  await press(/^Email/);
  await pressOnSheet("Discard");
  await emailOverview();
  expect(leaveSheet()).toBeNull();
  // Nothing stays "changed".
  await press(/^Timers/);
  expect(leaveSheet()).toBeNull();
});

test("one sheet shows when a second way out is taken over the first", async () => {
  await changedMailbox();
  await press(/bills@home\.example/);
  await press(/^Timers/);
  expect(screen.getAllByText("Save your changes?")).toHaveLength(1);
  await pressOnSheet("Discard");
  expect(heading()).toBe("Timers");
});

test("Save on the sheet stores a mailbox and opens the other one", async () => {
  await changedMailbox();
  await press(/bills@home\.example/);
  await pressOnSheet("Save");
  await screen.findByRole("heading", { name: "bills@home.example" });
  expect(leaveSheet()).toBeNull();
});

test("on a phone, Back from a changed mailbox asks first", async () => {
  onPhone = true;
  await changedMailbox();
  await pressBack();
  expect(screen.getAllByText("Save your changes?")).toHaveLength(1);
  await pressOnSheet("Discard");
  await emailOverview();
  await pressBack();
  expect(leaveSheet()).toBeNull();
  await press(/^Timers/);
  expect(heading()).toBe("Timers");
});

test("Set a model asks once, then opens AI providers", async () => {
  showFrame();
  await press(/^Email/);
  await userEvent.click(await screen.findByRole("combobox"));
  await userEvent.click(await screen.findByRole("option", { name: "1 month" }));
  await press("Set a model");
  expect(screen.getAllByText("Save your changes?")).toHaveLength(1);
  await pressOnSheet("Discard");
  await screen.findByText("Not set. No email text goes to an AI.");
  expect(leaveSheet()).toBeNull();
  expect(screen.queryByText("Household mailboxes")).toBeNull();
  await screen.findByText("OpenRouter");
});

test("in a narrow window the wait line is in view without a page", async () => {
  inNarrowWindow = true;
  showFrame();
  await press("Devices");
  await act(async () => {
    bridge.request("people.list", {}).catch(() => {});
  });
  const lines = screen.getAllByRole("progressbar", {
    name: "Waiting for the server",
  });
  expect(lines).toHaveLength(1);
  expect(lines[0]?.closest(".hidden")).toBeNull();
});

test("leaving Wallpapers and Clipboard with changes asks first", async () => {
  showFrame();
  await press(/^Wallpapers/);
  await userEvent.click(
    await screen.findByRole("switch", { name: "Members may add pictures" }),
  );
  await press(/^Clipboard/);
  expect(leaveSheet()).not.toBeNull();
  await pressOnSheet("Discard");
  await userEvent.click(await screen.findByRole("combobox"));
  await userEvent.click(
    await screen.findByRole("option", { name: "One month" }),
  );
  await press(/^Timers/);
  expect(leaveSheet()).not.toBeNull();
  await pressOnSheet("Discard");
  expect(heading()).toBe("Timers");
});
