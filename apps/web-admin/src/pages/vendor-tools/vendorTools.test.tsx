// @vitest-environment jsdom

import type { Bridge, Envelope, VendorToolState } from "@heem/bridge";
import { ReducedMotionProvider } from "@heem/ui";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeAll, expect, test } from "vitest";
import { createServerVendorToolsApi, VendorToolsPage } from "./index";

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

/** A bridge that records the requests and answers each with a tool's state. */
function fakeBridge(tools: VendorToolState[]) {
  const sent: { type: string; body: unknown }[] = [];
  const bridge = {
    request: async (type: string, body: unknown): Promise<Envelope> => {
      sent.push({ type, body });
      if (type === "vendor_tools.list") {
        return { type: "vendor_tools.states", id: 1, body: { tools } };
      }
      return { type: "vendor_tools.state", id: 1, body: { state: tools[0] } };
    },
    on: () => () => {},
  } as unknown as Bridge;
  return { bridge, sent };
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
