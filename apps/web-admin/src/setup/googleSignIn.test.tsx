// @vitest-environment jsdom

import { HeemIconProvider } from "@heem/assets/icons";
import type { Bridge } from "@heem/bridge";
import { ReducedMotionProvider } from "@heem/ui";
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ReactNode } from "react";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { GoogleAccountsGroup } from "../pages/people/GoogleAccountsGroup";
import { SignInPane } from "./SetupScreen";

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

const CODE = {
  attempt_token: "secret-token",
  user_code: "GQVQ-JKEC",
  verification_url: "https://www.google.com/device",
  valid_for_ms: 1_800_000,
};
const ACCOUNT = {
  google_account_id: "g-1",
  account_email: "robin.private@gmail.com",
  linked_at: 0,
};

/** A bridge that gives the next answer of a list for each type. The last one stays. */
function bridgeWith(answers: Record<string, [string, unknown][]>) {
  const request = vi.fn(async (type: string, _body: unknown) => {
    const list = answers[type] ?? [];
    const [answer, body] = (list.length > 1 ? list.shift() : list[0]) ?? [
      "permission.denied",
      {},
    ];
    return { type: answer, id: 1, body };
  });
  const send = vi.fn();
  const bridge = { send, on: () => () => {}, request };
  return { bridge: bridge as unknown as Bridge, request, send };
}

const show = (page: ReactNode) =>
  render(
    <ReducedMotionProvider reduced>
      <HeemIconProvider>{page}</HeemIconProvider>
    </ReducedMotionProvider>,
  );

/** The person comes back from Google's page. */
const comeBack = () => document.dispatchEvent(new Event("visibilitychange"));

test("going back and leaving the page tell the server, and a code runs out without it", async () => {
  const { bridge, send } = bridgeWith({
    "google_accounts.read": [
      ["google_accounts.list", { is_set_up: true, accounts: [] }],
    ],
    "google_accounts.link": [
      ["signin.google_code", CODE],
      ["signin.google_code", CODE],
      ["signin.google_code", { ...CODE, valid_for_ms: 50 }],
    ],
  });
  const user = userEvent.setup();
  const press = async (name: string) =>
    user.click(await screen.findByRole("button", { name }));
  const cancelled = [
    "google_accounts.link_cancel",
    { attempt_token: "secret-token" },
  ];
  const { unmount } = show(<GoogleAccountsGroup bridge={bridge} />);
  await press("Link a Google account");
  await press("Cancel");
  expect(send.mock.calls).toEqual([cancelled]);
  await press("Link a Google account");
  await screen.findByText("GQVQ-JKEC");
  unmount();
  expect(send.mock.calls).toEqual([cancelled, cancelled]);

  show(<GoogleAccountsGroup bridge={bridge} />);
  await press("Link a Google account");
  await screen.findByText(/That code has run out/);
  expect(screen.queryByText("GQVQ-JKEC")).toBeNull();
});

test("a code typed on Google's page signs this browser in", async () => {
  const { bridge, request, send } = bridgeWith({
    "signin.methods_read": [["signin.methods", { has_google: true }]],
    "signin.google_start": [["signin.google_code", CODE]],
    "signin.google_check": [
      ["signin.google_waiting", {}],
      ["signin.accepted", {}],
    ],
    "signin.register": [["signin.granted", { device: "browser-1" }]],
  });
  const onContinue = vi.fn();
  const user = userEvent.setup();
  show(<SignInPane bridge={bridge} plain onContinue={onContinue} />);
  await user.click(
    await screen.findByRole("button", { name: "Sign in with Google" }),
  );
  await screen.findByText("GQVQ-JKEC");
  screen.getByText("google.com/device");
  comeBack();
  await vi.waitFor(() =>
    expect(request).toHaveBeenCalledWith("signin.google_check", {
      attempt_token: "secret-token",
    }),
  );
  expect(onContinue).not.toHaveBeenCalled();
  await vi.waitFor(() => {
    comeBack();
    expect(onContinue).toHaveBeenCalledWith("", "browser-1");
  });
  expect(send).not.toHaveBeenCalled();
});

test("an account that nobody here has goes back to the email, and says so", async () => {
  const { bridge } = bridgeWith({
    "signin.methods_read": [["signin.methods", { has_google: true }]],
    "signin.google_start": [["signin.google_code", CODE]],
    "signin.google_check": [
      ["signin.google_refused", { reason: "unknown_account" }],
    ],
  });
  const user = userEvent.setup();
  show(<SignInPane bridge={bridge} plain onContinue={() => {}} />);
  await user.click(
    await screen.findByRole("button", { name: "Sign in with Google" }),
  );
  await screen.findByText("GQVQ-JKEC");
  comeBack();
  await screen.findByText(/Nobody here has this Google account/);
  screen.getByLabelText("Email");
});

test("a person links an account and removes it", async () => {
  const { bridge, request } = bridgeWith({
    "google_accounts.read": [
      ["google_accounts.list", { is_set_up: true, accounts: [] }],
    ],
    "google_accounts.link": [["signin.google_code", CODE]],
    "google_accounts.link_check": [
      ["google_accounts.list", { is_set_up: true, accounts: [ACCOUNT] }],
    ],
    "google_accounts.unlink": [
      ["google_accounts.list", { is_set_up: true, accounts: [] }],
    ],
  });
  const user = userEvent.setup();
  show(<GoogleAccountsGroup bridge={bridge} />);
  await user.click(
    await screen.findByRole("button", { name: "Link a Google account" }),
  );
  await screen.findByText("GQVQ-JKEC");
  comeBack();
  await user.click(
    await screen.findByRole("button", {
      name: "Remove robin.private@gmail.com",
    }),
  );
  await vi.waitFor(() =>
    expect(screen.queryByText("robin.private@gmail.com")).toBeNull(),
  );
  expect(request).toHaveBeenCalledWith("google_accounts.unlink", {
    google_account_id: "g-1",
  });
});
