// @vitest-environment jsdom

import type { Bridge } from "@heem/bridge";
import type { ClosedCards, EnrolmentRecorder } from "@heem/screens";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { onDevice } from "../platform/platform.fake";
import { deviceForm } from "./device-form";
import { SetupScreen } from "./SetupScreen";
import { TRY_HOME_AGAIN_MS } from "./useJoinRequest";

vi.mock("./device-form", () => ({ deviceForm: vi.fn() }));

const wrapper = onDevice({
  // No search can run, so the address is typed.
  watchServers: (_walk, _found, failed) => {
    failed();
    return () => {};
  },
  enrolment: {
    recorder: {} as EnrolmentRecorder,
    closedCards: {} as ClosedCards,
  },
});

afterEach(cleanup);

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

type Listener = (body: unknown, envelope: { re?: string }) => void;

/**
 * Start the set-up on such a device, up to the typed address. With
 * `isLostOnceAsked` home goes away right after it answered who asks to join.
 */
function onServerPane(
  form: "desktop" | "tablet" | "phone",
  typed: string,
  isLostOnceAsked = false,
) {
  vi.mocked(deviceForm).mockReturnValue(form);
  const listeners = new Map<string, Set<Listener>>();
  const hear = (type: string, body: unknown) => {
    for (const listener of [...(listeners.get(type) ?? [])])
      listener(body, { re: "m1" });
  };
  const send = vi.fn((_type: string, _body: unknown) => "m1");
  const bridge = {
    send,
    // Home answers only who asks to join.
    request: (type: string) => {
      if (type !== "signin.ask_to_join")
        return Promise.resolve({ type: "permission.denied", body: {} });
      const lose = () => hear("session.connect_failed", { failure: "lost" });
      // After the answer is taken, and before the page shows it.
      if (isLostOnceAsked) queueMicrotask(() => queueMicrotask(lose));
      return Promise.resolve({
        type: "signin.waiting",
        body: { waiting_token: "t1", match_number: 47 },
      });
    },
    on: (type: string, listener: Listener) => {
      const all = listeners.get(type) ?? new Set();
      listeners.set(type, all.add(listener));
      return () => all.delete(listener);
    },
  } as unknown as Bridge;
  render(<SetupScreen bridge={bridge} walk={false} onFinished={() => {}} />, {
    wrapper,
  });
  fireEvent.click(screen.getByRole("button", { name: "Get started" }));
  fireEvent.change(screen.getByLabelText("Server address"), {
    target: { value: typed },
  });
  fireEvent.click(screen.getByRole("button", { name: "Continue" }));
  const tell = (type: string, body: unknown) => act(() => hear(type, body));
  return { send, tell };
}

test("after the restart only the voice step is left, and Not now skips it", async () => {
  vi.mocked(deviceForm).mockReturnValue("desktop");
  const bridge = {
    on: () => () => {},
    request: async () => ({
      type: "device_copy.enrolment",
      body: { state: { parts: [] } },
    }),
  } as unknown as Bridge;
  const done = vi.fn();
  const finished = vi.fn();
  const setUp = (signedIn: boolean) => (
    <SetupScreen
      bridge={bridge}
      walk={false}
      onlyVoiceStep
      signedIn={signedIn}
      onVoiceStepDone={done}
      onFinished={finished}
    />
  );
  const { rerender } = render(setUp(false), { wrapper });
  expect(screen.queryByText("Hello")).toBeNull();
  expect(done).not.toHaveBeenCalled();

  rerender(setUp(true));
  const notNow = await screen.findByText("Not now");
  expect(done).toHaveBeenCalledOnce();
  expect(finished).not.toHaveBeenCalled();
  fireEvent.click(notNow);
  expect(finished).toHaveBeenCalledOnce();
});

test("while home stays away the app opens, and the voice step is not done", async () => {
  vi.useFakeTimers();
  try {
    vi.mocked(deviceForm).mockReturnValue("desktop");
    const bridge = {
      on: () => () => {},
      request: async () => ({ type: "device_copy.enrolment", body: {} }),
    } as unknown as Bridge;
    const done = vi.fn();
    const finished = vi.fn();
    render(
      <SetupScreen
        bridge={bridge}
        walk={false}
        onlyVoiceStep
        onVoiceStepDone={done}
        onFinished={finished}
      />,
      { wrapper },
    );
    await vi.advanceTimersByTimeAsync(14_000);
    expect(finished).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(4_000);
    expect(finished).toHaveBeenCalledOnce();
    expect(done).not.toHaveBeenCalled();
  } finally {
    vi.useRealTimers();
  }
});

test.each([
  ["tablet", "tablet"],
  ["phone", "phone"],
  ["desktop", "computer"],
] as const)("a %s is asked whose it is", (form, word) => {
  const { tell } = onServerPane(form, "heem.local");
  tell("session.welcome", {});
  expect(screen.getByRole("radio", { name: /Household/ })).toBeTruthy();
  expect(
    screen.getByRole("radio", { name: /Personal/, checked: true }),
  ).toBeTruthy();
  expect(screen.getByText(new RegExp(`My ${word}\\.`))).toBeTruthy();
});

test("the server step stays until the server answers, and says what is wrong", () => {
  const { send, tell } = onServerPane("phone", "https://192.168.1.99/");
  expect(send).toHaveBeenCalledWith("session.connect", {
    address: "192.168.1.99",
  });
  expect(screen.queryByRole("radio")).toBeNull();
  tell("session.connect_failed", { reason: "", failure: "unreachable" });
  expect(screen.getByRole("alert").textContent).toMatch(/Nothing answers/);
  const field = screen.getByLabelText("Server address");
  expect(field.getAttribute("aria-invalid")).toBe("true");

  // Typing on takes the problem away. Its words fade out, so the field tells.
  fireEvent.change(field, { target: { value: "192.168.1.2" } });
  expect(field.getAttribute("aria-invalid")).toBeNull();
});

test("an installed household device goes on with its request on a new connection", async () => {
  vi.useFakeTimers();
  try {
    const { send, tell } = onServerPane("tablet", "heem.local");
    tell("session.welcome", {});
    fireEvent.click(screen.getByRole("radio", { name: /Household/ }));
    fireEvent.click(screen.getByRole("button", { name: "Continue" }));
    expect(screen.getByText("An admin approves this tablet.")).toBeTruthy();
    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "Continue" }));
    });
    expect(screen.getByText("47")).toBeTruthy();

    tell("session.connect_failed", { failure: "lost" });
    expect(screen.getByText(/^Home cannot be reached/)).toBeTruthy();
    send.mockClear();
    await act(() => vi.advanceTimersByTimeAsync(TRY_HOME_AGAIN_MS));
    expect(send).toHaveBeenCalledWith("session.connect", {
      address: "heem.local",
    });
    tell("session.welcome", {});
    await act(async () => {});
    expect(send).toHaveBeenCalledWith(
      "signin.ask_to_join",
      expect.objectContaining({ waiting_token: "t1" }),
    );
    tell("signin.approved", { waiting_token: "t1" });
    expect(screen.getByLabelText("Device name")).toBeTruthy();

    // An admin takes it back after all.
    tell("signin.refused", { reason: "not_approved" });
    tell("session.connect_failed", {});
    expect(screen.getByRole("alert").textContent).toBe(
      "An admin did not approve this device.",
    );
  } finally {
    vi.useRealTimers();
  }
});

test("home that goes right after it took the request is tried again", async () => {
  vi.useFakeTimers();
  try {
    const { send, tell } = onServerPane("tablet", "heem.local", true);
    tell("session.welcome", {});
    fireEvent.click(screen.getByRole("radio", { name: /Household/ }));
    fireEvent.click(screen.getByRole("button", { name: "Continue" }));
    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "Continue" }));
    });
    expect(screen.getByText("47")).toBeTruthy();
    expect(screen.getByText(/^Home cannot be reached/)).toBeTruthy();
    send.mockClear();
    await act(() => vi.advanceTimersByTimeAsync(TRY_HOME_AGAIN_MS));
    expect(send).toHaveBeenCalledWith("session.connect", {
      address: "heem.local",
    });
    tell("session.welcome", {});
    await act(async () => {});
    expect(send).toHaveBeenCalledWith(
      "signin.ask_to_join",
      expect.objectContaining({ waiting_token: "t1" }),
    );
  } finally {
    vi.useRealTimers();
  }
});

test("what is no address is not tried", () => {
  const { send } = onServerPane("phone", "my server");
  expect(send).not.toHaveBeenCalled();
  expect(screen.getByRole("alert").textContent).toMatch(/not a server address/);
});
