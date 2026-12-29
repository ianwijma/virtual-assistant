// @vitest-environment jsdom

import type { Bridge } from "@heem/bridge";
import { ReducedMotionProvider } from "@heem/ui";
import { act } from "react";
import { createRoot } from "react-dom/client";
import { beforeAll, expect, test } from "vitest";
import { LauncherView } from "./LauncherView";

beforeAll(() => {
  // React's `act` asks for this outside a testing library.
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  // jsdom has none of these; the components ask for them.
  window.matchMedia = (query: string) =>
    ({
      matches: false,
      media: query,
      addEventListener: () => {},
      removeEventListener: () => {},
    }) as unknown as MediaQueryList;
  window.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
  Element.prototype.scrollIntoView = () => {};
});

// An email approval: its tool reads the call back, so it has no rows.
const approval = {
  notification_id: "a1",
  owner: { type: "person", person: "p1" },
  kind: "approval",
  source_name: "assistant",
  title: "Send this reply to Sam?",
  body: "",
  arrived_at: Date.now(),
  section: "needs_attention",
  needs_answer: true,
  seen_by: [],
  waiting_for_source: false,
};

test("an approval that is read back has Approve and Deny, no reply field", async () => {
  const bridge = {
    send: () => 1,
    request: async () => ({ type: "none", id: 1, body: {} }),
    on: (type: string, listener: (body: unknown) => void) => {
      if (type === "notifications.delivered") {
        listener({ notification: approval });
      }
      return () => {};
    },
    subscribe: () => () => {},
  } as unknown as Bridge;
  const page = document.body.appendChild(document.createElement("div"));
  const root = createRoot(page);
  await act(async () =>
    root.render(
      <ReducedMotionProvider reduced>
        <LauncherView
          bridge={bridge}
          usage={{ scores: async () => new Map(), used: async () => {} }}
          active
          assistantName="Juno"
          personName="Ada"
          onOpenAssistant={() => {}}
          onOpenSettings={() => {}}
          onClose={() => {}}
        />
      </ReducedMotionProvider>,
    ),
  );
  // The innermost element with these words: a click on it reaches its row.
  const press = async (words: string) => {
    const found = [...page.querySelectorAll<HTMLElement>("*")].find(
      (element) =>
        element.children.length === 0 && element.textContent === words,
    );
    expect(found).toBeTruthy();
    await act(async () => found?.click());
  };
  await press("Notifications");
  await press(approval.title);
  const buttons = [...page.querySelectorAll("button")].map(
    (button) => button.textContent,
  );
  expect(buttons).toContain("Approve");
  expect(buttons).toContain("Deny");
  expect(page.querySelector("[data-reply]")).toBeNull();
  await act(async () => root.unmount());
});

test("a chat message whose application takes a reply can be replied to", async () => {
  const chat = (id: string, title: string, can_reply?: boolean) => ({
    ...approval,
    notification_id: id,
    kind: "notification",
    source_name: "Chat",
    title,
    needs_answer: false,
    forwarded_from: {
      device: "d1",
      application: "Chat",
      source_key: id,
      ...(can_reply ? { can_reply } : {}),
    },
  });
  const sent: unknown[] = [];
  const bridge = {
    send: (type: string, body: unknown) => sent.push({ type, body }),
    request: async () => ({ type: "none", id: 1, body: {} }),
    on: (type: string, listener: (body: unknown) => void) => {
      if (type === "notifications.delivered") {
        listener({ notification: chat("c1", "Sam", true) });
        listener({ notification: chat("c2", "Build done") });
      }
      return () => {};
    },
    subscribe: () => () => {},
  } as unknown as Bridge;
  const page = document.body.appendChild(document.createElement("div"));
  const root = createRoot(page);
  await act(async () =>
    root.render(
      <ReducedMotionProvider reduced>
        <LauncherView
          bridge={bridge}
          usage={{ scores: async () => new Map(), used: async () => {} }}
          active
          signedIn
          assistantName="Juno"
          personName="Ada"
          onOpenAssistant={() => {}}
          onOpenSettings={() => {}}
          onClose={() => {}}
        />
      </ReducedMotionProvider>,
    ),
  );
  const press = async (words: string) => {
    const found = [...page.querySelectorAll<HTMLElement>("*")].find(
      (element) =>
        element.children.length === 0 && element.textContent === words,
    );
    expect(found).toBeTruthy();
    await act(async () => found?.click());
  };
  const key = (on: Element, name: string) =>
    act(async () => {
      on.dispatchEvent(
        new KeyboardEvent("keydown", {
          key: name,
          bubbles: true,
          cancelable: true,
        }),
      );
    });
  await press("Notifications");
  // Its application takes no reply: no field.
  await press("Build done");
  expect(page.querySelector("[data-reply]")).toBeNull();
  const line = page.querySelector("[data-launcher-head] input");
  if (!line) throw new Error("no search line");
  await key(line, "Escape");

  await press("Sam");
  const field = page.querySelector<HTMLTextAreaElement>(
    "[data-reply] textarea",
  );
  if (!field) throw new Error("no reply field");
  await act(async () => {
    Object.getOwnPropertyDescriptor(
      HTMLTextAreaElement.prototype,
      "value",
    )?.set?.call(field, "On my way");
    field.dispatchEvent(new Event("input", { bubbles: true }));
  });
  // Back without sending, and another one read: the words wait with their own.
  await key(field, "Escape");
  await press("Build done");
  expect(page.querySelector("[data-reply]")).toBeNull();
  await key(line, "Escape");
  await press("Sam");
  const again = page.querySelector<HTMLTextAreaElement>(
    "[data-reply] textarea",
  );
  if (!again) throw new Error("no reply field");
  expect(again.value).toBe("On my way");
  await key(again, "Enter");
  expect(sent).toContainEqual({
    type: "notifications.acted",
    body: {
      notification_id: "c1",
      action: { type: "reply", text: "On my way" },
    },
  });
  await act(async () => root.unmount());
});

test("a reply to an email is shown once more, and stays when it was not sent", async () => {
  const email = {
    ...approval,
    notification_id: "e1",
    kind: "notification",
    source_name: "email",
    title: "Carol",
    body: "Lunch tomorrow",
    needs_answer: false,
  };
  const sent: { type: string; body: unknown }[] = [];
  const listeners = new Map<string, Set<(body: unknown) => void>>();
  const bridge = {
    send: (type: string, body: unknown) => sent.push({ type, body }),
    request: async (type: string) =>
      type === "email.get"
        ? {
            type: "email.email",
            id: 1,
            body: {
              email: {
                reply_address: "carol@example.com",
                reply_subject: "Re: Lunch tomorrow",
                mailbox_address: "ada@example.com",
              },
            },
          }
        : { type: "none", id: 1, body: {} },
    on: (type: string, listener: (body: unknown) => void) => {
      const all = listeners.get(type) ?? new Set();
      listeners.set(type, all.add(listener));
      if (type === "notifications.delivered") listener({ notification: email });
      return () => all.delete(listener);
    },
    subscribe: () => () => {},
  } as unknown as Bridge;
  const page = document.body.appendChild(document.createElement("div"));
  const root = createRoot(page);
  await act(async () =>
    root.render(
      <ReducedMotionProvider reduced>
        <LauncherView
          bridge={bridge}
          usage={{ scores: async () => new Map(), used: async () => {} }}
          active
          signedIn
          assistantName="Juno"
          personId="p1"
          personName="Ada"
          onOpenAssistant={() => {}}
          onOpenSettings={() => {}}
          onClose={() => {}}
        />
      </ReducedMotionProvider>,
    ),
  );
  const press = async (words: string) => {
    const found = [...page.querySelectorAll<HTMLElement>("*")].find(
      (element) =>
        element.children.length === 0 && element.textContent === words,
    );
    expect(found).toBeTruthy();
    await act(async () => found?.click());
  };
  const field = () =>
    page.querySelector<HTMLTextAreaElement>("[data-reply] textarea");
  const enter = () =>
    act(async () => {
      field()?.dispatchEvent(
        new KeyboardEvent("keydown", {
          key: "Enter",
          bubbles: true,
          cancelable: true,
        }),
      );
    });
  const pressSend = () =>
    act(async () =>
      page.querySelector<HTMLButtonElement>("[data-send]")?.click(),
    );
  const replies = () =>
    sent
      .filter((one) => one.type === "email.reply_send")
      .map((one) => one.body as { attempt_key: string; reply_text: string });
  const tell = (type: string, body: unknown) =>
    act(async () => {
      for (const listener of listeners.get(type) ?? []) listener(body);
    });
  // What came of one press of Send: the last one, or another.
  const result = (outcome: string, press = replies().length - 1) =>
    tell("email.reply_result", {
      notification_id: "e1",
      attempt_key: replies()[press].attempt_key,
      outcome,
    });
  const type = (words: string) =>
    act(async () => {
      Object.getOwnPropertyDescriptor(
        HTMLTextAreaElement.prototype,
        "value",
      )?.set?.call(field(), words);
      field()?.dispatchEvent(new Event("input", { bubbles: true }));
    });

  await press("Notifications");
  await press("Carol");
  await type("Noon is fine");
  // Enter shows it once more and sends nothing.
  await enter();
  expect(page.textContent).toContain("Send this email?");
  expect(
    page.querySelector('[aria-label="To carol@example.com"]'),
  ).toBeTruthy();
  expect(
    page.querySelector('[aria-label="From ada@example.com"]'),
  ).toBeTruthy();
  expect(replies()).toHaveLength(0);
  await pressSend();
  expect(replies()).toEqual([
    {
      notification_id: "e1",
      attempt_key: expect.any(String),
      reply_address: "carol@example.com",
      reply_text: "Noon is fine",
    },
  ]);

  // It failed: the words are back in the field, and a line says why.
  await result("mail_server_failed");
  expect(field()?.value).toBe("Noon is fine");
  expect(page.textContent).toContain("Not sent: the mail server");
  // Emptied by the person: the words do not come back.
  await type("");
  await act(async () =>
    page
      .querySelector<HTMLElement>('[data-launcher-head] [aria-label="Back"]')
      ?.click(),
  );
  expect(field()).toBeNull();
  await press("Carol");
  expect(field()?.value).toBe("");
  await type("Noon is fine");

  // Again, and it is sent: back to the list.
  await enter();
  await pressSend();
  expect(replies()).toHaveLength(2);
  await result("sent");
  expect(page.querySelector("[data-reply]")).toBeNull();

  // The connection drops on the way, the person changes the words and sends
  // those. Then the first text turns out to be sent: that is never said of the
  // second one, which stays in the field.
  await press("Carol");
  await type("First text");
  await enter();
  await pressSend();
  await tell("session.connect_failed", {});
  expect(page.textContent).toContain("It is not known whether this was sent");
  // The notification has an answer now, such as "Bob replied": known after all.
  const change = (answer: object) =>
    tell("notifications.changed", { notification: { ...email, ...answer } });
  await change({ section: "settled", answer_text: "Bob replied" });
  expect(page.textContent).toContain("This email has a reply now");
  expect(page.textContent).not.toContain("It is not known whether");
  await change({});
  await type("Second text");
  await enter();
  await pressSend();
  expect(replies()).toHaveLength(4);
  await result("on_its_way");
  await result("sent", 2);
  expect(field()?.value).toBe("Second text");
  expect(page.textContent).toContain("Your earlier text was sent after all");
  // Never as a plain answer, which would reach nobody.
  expect(sent.some((one) => one.type === "notifications.acted")).toBe(false);
  await act(async () => root.unmount());
});

test("Ctrl K in the clipboard opens the item's actions and no other panel", async () => {
  const bridge = {
    send: () => 1,
    request: async (type: string) =>
      type === "clipboard.device_history_read"
        ? {
            type: "clipboard.device_history",
            id: 1,
            body: {
              clipboard_items: [
                {
                  clipboard_item_id: "c1",
                  content_kind: "text",
                  plain_text: "Oat milk",
                  copied_at: Date.now(),
                  pinned: false,
                  local_only: false,
                  from_password_manager: false,
                  source_device_id: "d1",
                },
              ],
            },
          }
        : { type: "none", id: 1, body: {} },
    on: () => () => {},
    subscribe: () => () => {},
  } as unknown as Bridge;
  const page = document.body.appendChild(document.createElement("div"));
  const root = createRoot(page);
  const usage = { scores: async () => new Map(), used: async () => {} };
  const show = (active: boolean) =>
    act(async () =>
      root.render(
        <ReducedMotionProvider reduced>
          <LauncherView
            bridge={bridge}
            usage={usage}
            active={active}
            assistantName="Juno"
            personName="Ada"
            onOpenAssistant={() => {}}
            onOpenSettings={() => {}}
            onClose={() => {}}
          />
        </ReducedMotionProvider>,
      ),
    );
  await show(true);
  const title = [...page.querySelectorAll<HTMLElement>("*")].find(
    (element) =>
      element.children.length === 0 && element.textContent === "Clipboard",
  );
  expect(title).toBeTruthy();
  await act(async () => title?.click());
  await act(async () => {
    page.querySelector("[data-launcher-head] input")?.dispatchEvent(
      new KeyboardEvent("keydown", {
        key: "k",
        ctrlKey: true,
        bubbles: true,
      }),
    );
  });
  const panels = page.querySelectorAll("[data-action-panel]");
  expect(panels).toHaveLength(1);
  expect(panels[0]?.textContent).toContain("Delete");
  // Hidden and shown again, the panel kept open takes the keyboard back.
  await show(false);
  (document.activeElement as HTMLElement).blur();
  await show(true);
  expect(panels[0]?.contains(document.activeElement)).toBe(true);
  const pressEscape = (from: Element) =>
    act(async () => {
      from.dispatchEvent(
        new KeyboardEvent("keydown", {
          key: "Escape",
          bubbles: true,
          cancelable: true,
        }),
      );
    });
  const back = () =>
    page.querySelector<HTMLElement>('[data-launcher-head] [aria-label="Back"]');
  // Esc closes the panel alone; the clipboard stays.
  await pressEscape(document.activeElement as Element);
  expect(page.querySelector("[data-action-panel]")).toBeNull();
  expect(back()).toBeTruthy();
  // With the keyboard outside the search line, Esc goes back to the actions.
  (document.activeElement as HTMLElement).blur();
  await pressEscape(document.body);
  expect(back()).toBeNull();
  // The Back button does the same.
  const again = [...page.querySelectorAll<HTMLElement>("*")].find(
    (element) =>
      element.children.length === 0 && element.textContent === "Clipboard",
  );
  if (!again) throw new Error("no Clipboard to open again");
  await act(async () => again.click());
  // It opened: its item is there, and so is the button.
  expect(page.textContent).toContain("Oat milk");
  const button = back();
  if (!button) throw new Error("no Back button");
  await act(async () => button.click());
  expect(back()).toBeNull();
  expect(page.textContent).not.toContain("Oat milk");
  await act(async () => root.unmount());
});
