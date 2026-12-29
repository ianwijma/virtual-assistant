// @vitest-environment jsdom

import { HeemIconProvider } from "@heem/assets/icons";
import { type Bridge, createBridge } from "@heem/bridge";
import { ReducedMotionProvider } from "@heem/ui";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { keepTyped } from "../typed/keptTyped";
import { createFakeAssistantInterface } from "./assistants";
import { createFakeServerTransport } from "./fakeServer";
import { SetupScreen } from "./SetupScreen";

afterEach(() => {
  cleanup();
  sessionStorage.clear();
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
      matches: false,
      media: query,
      addEventListener: () => {},
      removeEventListener: () => {},
    }) as unknown as MediaQueryList;
});

const REFUSED = { reason: "household_address_not_valid" };

/** The household step, against a server for which `.example` leads elsewhere. */
function householdStep(suggested?: string) {
  const sent: Record<string, unknown>[] = [];
  const bridge = {
    send: () => {},
    on: () => () => {},
    request: async (type: string, body: Record<string, unknown>) => {
      if (type !== "setup.household") return { type: "health.pong", body: {} };
      sent.push(body);
      const elsewhere =
        String(body.household_address).endsWith(".example") &&
        !body.household_address_confirmed;
      return elsewhere
        ? {
            type: "setup.refused",
            body: { reason: "household_address_elsewhere" },
          }
        : { type: "setup.saved", body: {} };
    },
  } as unknown as Bridge;
  const assistants = createFakeAssistantInterface();
  const onDone = vi.fn();
  const step = (address?: string) => (
    <ReducedMotionProvider reduced>
      <HeemIconProvider>
        <SetupScreen
          bridge={bridge}
          assistants={assistants}
          mailAccountSet
          suggestedHouseholdAddress={address}
          resume={{ step: 3, householdName: "" }}
          onDone={onDone}
        />
      </HeemIconProvider>
    </ReducedMotionProvider>
  );
  const view = render(step(suggested));
  return { sent, suggest: (address: string) => view.rerender(step(address)) };
}

const address = () => screen.getByLabelText("Address") as HTMLInputElement;
const press = (name: string) =>
  userEvent.click(screen.getByRole("button", { name }));
// The live region a screen reader hears.
const warning = () => screen.getByRole("status").textContent;
const warned = () =>
  waitFor(() => expect(warning()).toMatch(/does not lead to this server yet/));

test("an empty field is refused here; a suggestion fills it and is sent", async () => {
  const { sent, suggest } = householdStep();
  expect(address().value).toBe("");
  await press("Continue");
  expect(screen.getByText("Enter the address of your home.")).toBeTruthy();
  expect(sent).toEqual([]);

  suggest("192.168.1.20");
  expect(address().value).toBe("192.168.1.20");
  await press("Continue");
  await waitFor(() => expect(sent).toHaveLength(1));
  expect(sent[0]?.household_address).toBe("192.168.1.20");
  expect(sent[0]?.household_address_confirmed).toBeUndefined();
});

test("an address that leads elsewhere is sent again with the confirmation", async () => {
  const { sent } = householdStep("home.example");
  expect(warning()).toBe("");
  await press("Continue");
  await warned();
  const anyway = screen.getByRole("button", { name: "Continue anyway" });
  expect(anyway.getAttribute("aria-describedby")).toBe(
    screen.getByRole("status").id,
  );
  await press("Continue anyway");
  await waitFor(() => expect(sent).toHaveLength(2));
  expect(sent[1]?.household_address_confirmed).toBe(true);
});

test("changing the address takes the warning away", async () => {
  householdStep("home.example");
  await press("Continue");
  await warned();
  await userEvent.type(address(), "s");
  expect(warning()).toBe("");
  expect(screen.getByRole("button", { name: "Continue" })).toBeTruthy();
});

test("a typed address is not overwritten by a later suggestion", async () => {
  const { suggest } = householdStep("192.168.1.20");
  await userEvent.clear(address());
  await userEvent.type(address(), "home.lan");
  suggest("192.168.1.30");
  expect(address().value).toBe("home.lan");
});

test("while saving, the fields are frozen and a new suggestion does not show", async () => {
  let answer = () => {};
  const bridge = {
    send: () => {},
    on: () => () => {},
    request: () =>
      new Promise((resolve) => {
        answer = () => resolve({ type: "setup.refused", body: REFUSED });
      }),
  } as unknown as Bridge;
  const assistants = createFakeAssistantInterface();
  const step = (suggested: string) => (
    <ReducedMotionProvider reduced>
      <HeemIconProvider>
        <SetupScreen
          bridge={bridge}
          assistants={assistants}
          mailAccountSet
          suggestedHouseholdAddress={suggested}
          resume={{ step: 3, householdName: "" }}
          onDone={() => {}}
        />
      </HeemIconProvider>
    </ReducedMotionProvider>
  );
  const view = render(step("192.168.1.20"));
  await press("Continue");
  for (const label of ["Name", "Time zone", "Address"]) {
    expect(screen.getByLabelText(label).hasAttribute("disabled")).toBe(true);
  }
  view.rerender(step("192.168.1.30"));
  expect(address().value).toBe("192.168.1.20");
  answer();
  await waitFor(() => expect(address().disabled).toBe(false));
});

test("after a reload on the provider step, a changed address is said and Back shows the server's", async () => {
  // As in the built panel: the provider is saved on the server.
  vi.stubEnv("DEV", false);
  keepTyped("setup/provider", "ollama");
  keepTyped("setup/model", "llama3");
  keepTyped("setup/household-address", "home-a.lan");
  keepTyped("setup/seen-household-address", "home-a.lan");
  const sent: Record<string, unknown>[] = [];
  let suggest = () => {};
  let stored = "home-b.lan";
  const bridge = {
    send: () => {},
    on: () => () => {},
    request: async (type: string, body: Record<string, unknown>) => {
      if (type !== "setup.ai_provider")
        return { type: "health.pong", body: {} };
      sent.push(body);
      // `setup.needed` comes before the refusal.
      suggest();
      return {
        type: "setup.refused",
        body: { reason: "household_address_changed", detail: stored },
      };
    },
  } as unknown as Bridge;
  const assistants = createFakeAssistantInterface();
  const step = (suggested: string) => (
    <ReducedMotionProvider reduced>
      <HeemIconProvider>
        <SetupScreen
          bridge={bridge}
          assistants={assistants}
          mailAccountSet
          suggestedHouseholdAddress={suggested}
          resume={{ step: 4, householdName: "", device: "mock-device" }}
          onDone={() => {}}
        />
      </HeemIconProvider>
    </ReducedMotionProvider>
  );
  // The server has another one already: the tab still sends what it showed.
  const view = render(step("home-b.lan"));
  await press("Continue");
  await screen.findByText(/was changed to home-b\.lan in another window/);
  expect(sent[0]?.household_address).toBe("home-a.lan");

  // A third one, not shown here: Continue sends the one the line names, and is
  // refused with the third.
  stored = "home-c.lan";
  suggest = () => view.rerender(step("home-c.lan"));
  view.rerender(step("home-c.lan"));
  await press("Continue");
  await waitFor(() => expect(sent).toHaveLength(2));
  expect(sent[1]?.household_address).toBe("home-b.lan");
  await screen.findByText(/was changed to home-c\.lan in another window/);

  await press("Back");
  await screen.findByRole("heading", { name: "Your household" });
  expect(address().value).toBe("home-c.lan");
  // Not further back than this.
  expect(screen.queryByRole("button", { name: "Back" })).toBeNull();
  vi.unstubAllEnvs();
});

test("a tab that showed no address yet goes to the household step first", () => {
  render(
    <ReducedMotionProvider reduced>
      <HeemIconProvider>
        <SetupScreen
          bridge={createBridge(createFakeServerTransport())}
          assistants={createFakeAssistantInterface()}
          mailAccountSet
          suggestedHouseholdAddress="home-b.lan"
          resume={{ step: 4, householdName: "", device: "mock-device" }}
          onDone={() => {}}
        />
      </HeemIconProvider>
    </ReducedMotionProvider>,
  );
  expect(screen.getByRole("heading", { name: "Your household" })).toBeTruthy();
  expect(address().value).toBe("home-b.lan");
});

test("once the AI provider is saved, Back shows the saved address, read-only", async () => {
  keepTyped("setup/provider", "ollama");
  keepTyped("setup/model", "llama3");
  render(
    <ReducedMotionProvider reduced>
      <HeemIconProvider>
        <SetupScreen
          bridge={createBridge(createFakeServerTransport())}
          assistants={createFakeAssistantInterface()}
          mailAccountSet
          suggestedHouseholdAddress="192.168.1.20"
          resume={{ step: 3, householdName: "", device: "mock-device" }}
          onDone={() => {}}
        />
      </HeemIconProvider>
    </ReducedMotionProvider>,
  );
  await press("Continue");
  await screen.findByRole("heading", { name: "AI provider" });
  await press("Continue");
  await screen.findByRole("heading", { name: "Speech" });
  await press("Back");
  await screen.findByRole("heading", { name: "AI provider" });
  await press("Back");
  await screen.findByRole("heading", { name: "Your household" });
  expect(address().value).toBe("192.168.1.20");
  expect(address().readOnly).toBe(true);
  expect(screen.getByText(/already chosen and cannot be changed/)).toBeTruthy();
});
