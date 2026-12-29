// @vitest-environment jsdom

import { HeemIconProvider } from "@heem/assets/icons";
import type { Bridge } from "@heem/bridge";
import { ReducedMotionProvider } from "@heem/ui";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { createFakeAssistantInterface } from "./assistants";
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
const warning = () => screen.queryByText(/does not lead to this server yet/);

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
  await press("Continue");
  await screen.findByText(/does not lead to this server yet/);
  await press("Continue anyway");
  await waitFor(() => expect(sent).toHaveLength(2));
  expect(sent[1]?.household_address_confirmed).toBe(true);
});

test("changing the address takes the warning away", async () => {
  householdStep("home.example");
  await press("Continue");
  await screen.findByText(/does not lead to this server yet/);
  await userEvent.type(address(), "s");
  expect(warning()).toBeNull();
  expect(screen.getByRole("button", { name: "Continue" })).toBeTruthy();
});

test("a typed address is not overwritten by a later suggestion", async () => {
  const { suggest } = householdStep("192.168.1.20");
  await userEvent.clear(address());
  await userEvent.type(address(), "home.lan");
  suggest("192.168.1.30");
  expect(address().value).toBe("home.lan");
});
