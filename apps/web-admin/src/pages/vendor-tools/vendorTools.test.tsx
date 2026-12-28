// @vitest-environment jsdom

import type { Bridge, Envelope, VendorToolState } from "@heem/bridge";
import { ReducedMotionProvider } from "@heem/ui";
import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { type UnsavedForm, UnsavedForms } from "../../frame/unsavedForm";
import { createServerVendorToolsApi, VendorToolsPage } from "./index";
import { RELIST_MS } from "./VendorToolsPage";

afterEach(cleanup);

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

const notInstalled = (
  tool_name: VendorToolState["tool_name"],
): VendorToolState => ({
  tool_name,
  sign_in_warning: null,
  fixed_version: "1.0.0",
  installed_version: null,
  install: { type: "not_installed" },
  sign_in: { type: "unknown" },
});

const waiting: VendorToolState = {
  ...notInstalled("claude_code"),
  sign_in_warning: { warning_text: "A warning", documentation_link: null },
  installed_version: "1.0.0",
  install: { type: "installed" },
  sign_in: {
    type: "waiting",
    sign_in_attempt_id: "attempt-1",
    link: "https://example.com/sign-in",
    user_code: null,
    needs_pasted_code: true,
  },
};

/** A bridge that records the requests and answers each with a tool's state. The test may change `tools`. */
function fakeBridge(tools: VendorToolState[]) {
  const sent: { type: string; body: unknown }[] = [];
  const listeners = new Map<string, (body: unknown) => void>();
  const bridge = {
    request: async (type: string, body: unknown): Promise<Envelope> => {
      sent.push({ type, body });
      if (type === "vendor_tools.list") {
        return { type: "vendor_tools.states", id: 1, body: { tools } };
      }
      return { type: "vendor_tools.state", id: 1, body: { state: tools[0] } };
    },
    on: (type: string, listener: (body: unknown) => void) => {
      listeners.set(type, listener);
      return () => listeners.delete(type);
    },
  } as unknown as Bridge;
  const push = (type: string, body: unknown) => listeners.get(type)?.(body);
  return { bridge, sent, push };
}

const show = (bridge: Bridge) =>
  render(
    <ReducedMotionProvider reduced>
      <VendorToolsPage api={createServerVendorToolsApi(bridge)} />
    </ReducedMotionProvider>,
  );

test("Install sends the install message", async () => {
  const { bridge, sent } = fakeBridge([
    notInstalled("claude_code"),
    notInstalled("codex"),
  ]);
  show(bridge);
  const buttons = await screen.findAllByRole("button", { name: "Install" });
  expect(buttons).toHaveLength(2);
  await userEvent.click(buttons[1]);
  await waitFor(() =>
    expect(sent).toContainEqual({
      type: "vendor_tools.install",
      body: { tool_name: "codex" },
    }),
  );
});

test("a code that is sent on the way out says whether the server took it", async () => {
  const { bridge } = fakeBridge([waiting, notInstalled("codex")]);
  const ask = bridge.request;
  let refuses = true;
  bridge.request = (async (type: "vendor_tools.sign_in_code", body: never) =>
    type === "vendor_tools.sign_in_code" && refuses
      ? { type: "admin.refused", id: 1, body: { reason: "invalid_value" } }
      : ask(type, body)) as Bridge["request"];
  let form: UnsavedForm | undefined;
  render(
    <ReducedMotionProvider reduced>
      <UnsavedForms
        value={(_, now) => {
          form = now;
        }}
      >
        <VendorToolsPage api={createServerVendorToolsApi(bridge)} />
      </UnsavedForms>
    </ReducedMotionProvider>,
  );
  const send = async () => {
    await userEvent.type(
      await screen.findByLabelText("Code from the page"),
      "abc",
    );
    let went: boolean | undefined;
    await act(async () => {
      went = await form?.save();
    });
    return went;
  };
  // Refused: the frame stays on the page, which says why.
  expect(await send()).toBe(false);
  expect(screen.getByRole("alert").textContent).not.toBe("");
  refuses = false;
  expect(await send()).toBe(true);
});

test("a waiting sign-in shows the link and sends the pasted code", async () => {
  const { bridge, sent } = fakeBridge([waiting, notInstalled("codex")]);
  show(bridge);
  expect(
    await screen.findByRole("link", { name: "https://example.com/sign-in" }),
  ).toBeTruthy();
  expect(screen.getByText("A warning")).toBeTruthy();
  await userEvent.type(screen.getByLabelText("Code from the page"), "abc123");
  await userEvent.click(screen.getByRole("button", { name: "Send" }));
  await waitFor(() =>
    expect(sent).toContainEqual({
      type: "vendor_tools.sign_in_code",
      body: {
        tool_name: "claude_code",
        sign_in_attempt_id: "attempt-1",
        pasted_code: "abc123",
      },
    }),
  );
});

test("a late waiting state of a cancelled attempt is ignored", async () => {
  const tools = [waiting, notInstalled("codex")];
  const { bridge, push } = fakeBridge(tools);
  show(bridge);
  await screen.findByRole("link", { name: "https://example.com/sign-in" });
  tools[0] = { ...waiting, sign_in: { type: "signed_out" } };
  await userEvent.click(screen.getByRole("button", { name: "Cancel" }));
  await screen.findByRole("button", { name: "Sign in" });
  act(() => push("vendor_tools.state", { state: waiting }));
  expect(
    screen.queryByRole("link", { name: "https://example.com/sign-in" }),
  ).toBeNull();
  expect(screen.getByRole("button", { name: "Sign in" })).toBeTruthy();
});

test("a stuck download ends on the state the list gives", async () => {
  vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
  try {
    const tools: VendorToolState[] = [
      {
        ...notInstalled("claude_code"),
        install: { type: "downloading", percent: 40 },
      },
      notInstalled("codex"),
    ];
    const { bridge } = fakeBridge(tools);
    show(bridge);
    await screen.findByText("Downloading and checking: 40%");
    // The end of the download went to another connection.
    tools[0] = { ...waiting, sign_in: { type: "signed_out" } };
    await act(() => vi.advanceTimersByTimeAsync(RELIST_MS));
    expect(await screen.findByText("Installed: version 1.0.0")).toBeTruthy();
    expect(screen.queryByText(/Downloading/)).toBeNull();
  } finally {
    vi.useRealTimers();
  }
});
