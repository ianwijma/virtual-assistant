// @vitest-environment jsdom

import type { Bridge } from "@heem/bridge";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { LeaveKioskSheet } from "./LeaveKioskSheet";

const leave = vi.fn(async () => {});
const kiosk = { hold: vi.fn(), leave, leaveIfSwitchedOff: vi.fn() };
const deviceForm = vi.hoisted(() => vi.fn(() => "tablet"));
vi.mock("../setup/device-form", () => ({ deviceForm }));

afterEach(() => {
  cleanup();
  expect(kiosk.hold).not.toHaveBeenCalled();
  expect(kiosk.leaveIfSwitchedOff).not.toHaveBeenCalled();
  leave.mockReset();
});

// jsdom has no matchMedia or ResizeObserver; the components ask for them.
beforeAll(() => {
  globalThis.ResizeObserver = class {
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

const accepted = {
  type: "admin_confirmation.accepted",
  body: { valid_for_seconds: 300 },
};

/** Opens the sheet and enters a code; the server's answer to it is `answer`. */
async function enterCode(answer: () => Promise<unknown>) {
  const listeners: [string, () => void][] = [];
  const bridge = {
    request: async (type: string) =>
      type === "admin_confirmation.check_code"
        ? answer()
        : { type: "admin_confirmation.code_requested", body: {} },
    on: (type: string, listener: () => void) => {
      listeners.push([type, listener]);
      return () => {};
    },
  } as unknown as Bridge;
  const onClose = vi.fn();
  render(
    <LeaveKioskSheet
      kiosk={kiosk}
      open
      bridge={bridge}
      signedIn
      onClose={onClose}
    />,
  );
  fireEvent.click(screen.getByRole("button", { name: "Send code" }));
  fireEvent.change(await screen.findByLabelText("An admin's code"), {
    target: { value: "123456" },
  });
  await act(async () => {
    fireEvent.click(screen.getByRole("button", { name: "Leave" }));
  });
  const emit = (type: string) =>
    act(async () => {
      for (const [heard, listener] of listeners) if (heard === type) listener();
    });
  return { onClose, emit };
}

test("opening the sheet sends nothing", () => {
  const request = vi.fn();
  const bridge = { request, on: () => () => {} } as unknown as Bridge;
  render(
    <LeaveKioskSheet
      kiosk={kiosk}
      open
      bridge={bridge}
      signedIn
      onClose={() => {}}
    />,
  );
  expect(screen.getByRole("button", { name: "Send code" })).toBeTruthy();
  expect(request).not.toHaveBeenCalled();
});

test("an accepted code leaves kiosk mode at once", async () => {
  const { onClose } = await enterCode(async () => accepted);
  expect(leave).toHaveBeenCalledOnce();
  expect(onClose).toHaveBeenCalled();
});

test("the sheet stays with its line when the phone cannot leave", async () => {
  deviceForm.mockReturnValueOnce("phone");
  leave.mockRejectedValueOnce("no permission");
  const { onClose } = await enterCode(async () => accepted);
  expect(
    screen.getByText("The phone could not leave kiosk mode. Try again."),
  ).toBeTruthy();
  // The code is used up: the sheet asks for a new one.
  expect(screen.getByRole("button", { name: "Send code" })).toBeTruthy();
  expect(onClose).not.toHaveBeenCalled();
});

test("a yes from before a reconnect leaves nothing", async () => {
  let answer: (value: unknown) => void = () => {};
  const { emit } = await enterCode(
    () =>
      new Promise((resolve) => {
        answer = resolve;
      }),
  );
  await emit("session.welcome");
  await act(async () => answer(accepted));
  expect(leave).not.toHaveBeenCalled();
  expect(screen.getByText("Home cannot be reached. Try again.")).toBeTruthy();
});
