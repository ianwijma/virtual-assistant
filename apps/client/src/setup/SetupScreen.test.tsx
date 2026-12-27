// @vitest-environment jsdom

import type { Bridge } from "@heem/bridge";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { deviceForm } from "./device-form";
import { SetupScreen } from "./SetupScreen";

vi.mock("./device-form", () => ({ deviceForm: vi.fn() }));
vi.mock("./serverSearch", () => ({
  canChoose: () => true,
  firstChoosable: () => undefined,
  // No search can run, so the address is typed.
  watchServers: (_walk: boolean, _found: unknown, failed: () => void) => {
    failed();
    return () => {};
  },
}));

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

/** Start the set-up on such a device and go on from the server pane. */
function pastServerPane(form: "desktop" | "tablet" | "phone") {
  vi.mocked(deviceForm).mockReturnValue(form);
  const bridge = { send: () => "m1", on: () => () => {} } as unknown as Bridge;
  render(<SetupScreen bridge={bridge} walk={false} onFinished={() => {}} />);
  fireEvent.click(screen.getByRole("button", { name: "Get started" }));
  fireEvent.change(screen.getByLabelText("Server address"), {
    target: { value: "heem.local" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Continue" }));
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
  const { rerender } = render(setUp(false));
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
  pastServerPane(form);
  expect(screen.getByRole("radio", { name: /Household/ })).toBeTruthy();
  expect(
    screen.getByRole("radio", { name: /Personal/, checked: true }),
  ).toBeTruthy();
  expect(screen.getByText(new RegExp(`My ${word}\\.`))).toBeTruthy();
});
