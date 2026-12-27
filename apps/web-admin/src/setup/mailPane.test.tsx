// @vitest-environment jsdom

import { HeemIconProvider } from "@heem/assets/icons";
import type { Bridge } from "@heem/bridge";
import { ReducedMotionProvider } from "@heem/ui";
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeAll, expect, test } from "vitest";
import { passwordToSend } from "../mail/gmail";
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

const fieldValue = (label: string) =>
  (screen.getByLabelText(label) as HTMLInputElement).value;

test("the Gmail app password is sent without its spaces, and Back finds the fields as typed", async () => {
  const sent: { type: string; body: unknown }[] = [];
  const bridge = {
    send: () => {},
    on: () => () => {},
    request: async (type: string, body: unknown) => {
      sent.push({ type, body });
      return { type: "setup.saved", id: 1, body: {} };
    },
  } as unknown as Bridge;
  const user = userEvent.setup();
  render(
    <ReducedMotionProvider reduced>
      <HeemIconProvider>
        <SetupScreen
          bridge={bridge}
          assistants={createFakeAssistantInterface()}
          mailAccountSet={false}
          resume={{ step: 1, householdName: "" }}
          onDone={() => {}}
        />
      </HeemIconProvider>
    </ReducedMotionProvider>,
  );
  await user.click(screen.getByRole("button", { name: "Use Gmail" }));
  await user.type(screen.getByLabelText("User name"), "ada@gmail.com");
  await user.type(screen.getByLabelText("Password"), "abcd efgh ijkl mnop");
  await user.click(screen.getByRole("button", { name: "Continue" }));
  await screen.findByRole("heading", { name: "Your email" });
  expect(sent).toMatchObject([
    {
      type: "setup.mail_account",
      body: {
        host: "smtp.gmail.com",
        port: 465,
        security: "tls",
        password: "abcdefghijklmnop",
      },
    },
  ]);

  await user.click(screen.getByRole("button", { name: "Back" }));
  await screen.findByRole("heading", { name: "Mail account" });
  expect(fieldValue("Host")).toBe("smtp.gmail.com");
  expect(fieldValue("User name")).toBe("ada@gmail.com");
  expect(fieldValue("Password")).toBe("abcd efgh ijkl mnop");
  expect(
    screen.getByRole("region", { name: "Gmail app password" }),
  ).toBeTruthy();
});

test("only Gmail's password loses its white space", () => {
  expect(passwordToSend("smtp.gmail.com", "ab\u00a0cd ef")).toBe("abcdef");
  expect(passwordToSend("mail.example.org", "two words")).toBe("two words");
});
