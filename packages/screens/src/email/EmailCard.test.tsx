// @vitest-environment jsdom

import type { Bridge } from "@heem/bridge";
import { ReducedMotionProvider } from "@heem/ui";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { ChatScreen } from "../chat/ChatScreen";
import { fakeCore } from "../quiet/fakeCore";
import { QuietProvider } from "../quiet/QuietProvider";
import { EmailCard, EmailSheetLayer } from "./EmailCard";
import { goneNotice, useEmailWords } from "./useEmailWords";

beforeAll(() => {
  // jsdom has neither; the core components ask for them.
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
});

afterEach(cleanup);

/** A bridge with one email, or none, that records what is sent. */
function fakeBridge(email: Record<string, unknown> | null) {
  const sent: [string, unknown][] = [];
  const listeners = new Map<
    string,
    (body: unknown, envelope: unknown) => void
  >();
  const bridge = {
    send: (type: string, body: unknown) => sent.push([type, body]),
    request: async () => ({ type: "email.email", body: { email } }),
    on: (type: string, listener: (body: unknown) => void) => {
      listeners.set(type, listener);
      return () => {};
    },
  } as unknown as Bridge;
  const bring = (type: string, body: unknown, re: number) =>
    act(() => listeners.get(type)?.(body, { type, re, body }));
  return { bridge, sent, bring };
}

const reference = { kind: "email", email_id: "email-1" } as const;
const nothing = () => {};

test("the email's words show as plain characters and do nothing", async () => {
  const hostile =
    '<img src="https://evil.example/x" onerror="alert(1)"> [x](http://y) javascript:alert(1) https://evil.example';
  const { bridge } = fakeBridge({
    email_id: "email-1",
    from_display: "<b>Mallory</b>",
    from_address: "m@example.com",
    subject: "<a href='https://evil.example'>Win</a>",
    sent_at: null,
    text: hostile,
    attachment_count: 0,
    message_id_header: null,
    has_login_code: false,
  });
  const view = render(
    <ReducedMotionProvider reduced>
      <EmailSheetLayer
        bridge={bridge}
        email={reference}
        copyCode={() => null}
        onReply={nothing}
        onAsk={nothing}
        onSummarise={nothing}
        onClose={nothing}
      />
    </ReducedMotionProvider>,
  );
  expect(await screen.findByText(hostile)).toBeTruthy();
  expect(screen.getByText("<b>Mallory</b>")).toBeTruthy();
  expect(view.container.querySelector("a, img, b, iframe")).toBeNull();
});

test("a long address is whole, can be scrolled and cannot be disguised", async () => {
  const address = `${"very-long-".repeat(20)}@example.com`;
  const sheet = (from_display: string, from_address: string) => {
    const { bridge } = fakeBridge({
      email_id: "email-1",
      from_display,
      from_address,
      subject: "Hello",
      sent_at: null,
      text: "Hi",
      attachment_count: 0,
      message_id_header: null,
      has_login_code: false,
    });
    return render(
      <ReducedMotionProvider reduced>
        <EmailSheetLayer
          bridge={bridge}
          email={reference}
          copyCode={() => null}
          onReply={nothing}
          onAsk={nothing}
          onSummarise={nothing}
          onClose={nothing}
        />
      </ReducedMotionProvider>,
    );
  };
  // jsdom lays nothing out: a line 200 wide with words 500 wide.
  let scrolled = 0;
  const sizes = { scrollWidth: 500, clientWidth: 200 };
  for (const [name, value] of Object.entries(sizes)) {
    Object.defineProperty(HTMLElement.prototype, name, {
      configurable: true,
      get: () => value,
    });
  }
  Object.defineProperty(HTMLElement.prototype, "scrollLeft", {
    configurable: true,
    get: () => scrolled,
    set: (to: number) => {
      scrolled = Math.max(0, Math.min(to, 300));
    },
  });
  sheet("Bank", address);
  const line = await screen.findByText(address);
  expect(line.getAttribute("tabindex")).toBe("0");
  expect(line.className).not.toContain("truncate");
  expect(scrolled).toBe(300);
  expect(line.className).toContain("linear-gradient(to_right");
  line.scrollLeft = 0;
  fireEvent.scroll(line);
  expect(line.className).toContain("linear-gradient(to_left");
  for (const name of ["scrollWidth", "clientWidth", "scrollLeft"]) {
    Reflect.deleteProperty(HTMLElement.prototype, name);
  }
  cleanup();

  // Without a name the address stands once, and a turning mark shows.
  const turned = "a\u202Emoc@example.com";
  sheet(turned, turned);
  expect(await screen.findAllByText("a[U+202E]moc@example.com")).toHaveLength(
    1,
  );
});

test("an email that is gone says so, with no buttons", async () => {
  const { bridge } = fakeBridge(null);
  render(
    <ReducedMotionProvider reduced>
      <EmailCard
        bridge={bridge}
        email={reference}
        copyCode={() => null}
        onOpen={nothing}
        onReply={nothing}
        onAsk={nothing}
        onSummarise={nothing}
        large
      />
    </ReducedMotionProvider>,
  );
  expect(await screen.findByText("This email is no longer kept")).toBeTruthy();
  expect(screen.queryByRole("button")).toBeNull();
});

test("an email that is opened while home is away does not load forever", async () => {
  const core = fakeCore();
  const { request } = core.bridge;
  // The core drops it: no answer comes.
  core.bridge.request = (type, body) =>
    type === "email.get" ? new Promise(() => {}) : request(type, body);
  render(
    <QuietProvider bridge={core.bridge}>
      <EmailCard
        bridge={core.bridge}
        email={reference}
        copyCode={() => null}
        onReply={nothing}
        onAsk={nothing}
        onSummarise={nothing}
        onOpen={nothing}
      />
    </QuietProvider>,
  );
  expect(screen.getByText("Loading the email…")).toBeTruthy();
  await core.stop();
  expect(screen.getByText("Cannot reach home right now")).toBeTruthy();
});

test("the row above the bar goes with the words or its cross, and refused words stay", () => {
  const { bridge, sent, bring } = fakeBridge(null);
  const plain = vi.fn();
  function Chat() {
    const words = useEmailWords(bridge, "juno", plain);
    return (
      <ReducedMotionProvider reduced>
        <button
          type="button"
          onClick={() =>
            words.start({
              about: { email: reference, purpose: "reply" },
              from: "Sam Visser",
              subject: "Dinner on Friday?",
            })
          }
        >
          start
        </button>
        <ChatScreen
          assistantName="Juno"
          entries={[]}
          widthClass="narrow"
          conversations={[]}
          onSend={words.send}
          about={words.about}
          onDropAbout={words.drop}
          draft={words.draft}
          onDraftChange={words.setDraft}
          notice={words.notice}
        />
      </ReducedMotionProvider>
    );
  }
  render(<Chat />);
  const bar = screen.getByRole("textbox") as HTMLTextAreaElement;
  const say = (text: string) => {
    fireEvent.change(bar, { target: { value: text } });
    fireEvent.click(screen.getByRole("button", { name: "Send" }));
  };

  fireEvent.click(screen.getByText("start"));
  expect(screen.getByText("Sam Visser")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Drop this email" }));
  expect(screen.queryByText("Sam Visser")).toBeNull();
  say("Hello");
  expect(plain.mock.calls[0]?.[0]).toBe("Hello");

  fireEvent.click(screen.getByText("start"));
  say("Friday works");
  expect(sent[0]).toEqual([
    "voice.typed",
    {
      assistant: "juno",
      text: "Friday works",
      about_email: { email: reference, purpose: "reply" },
    },
  ]);
  expect(screen.queryByText("Sam Visser")).toBeNull();
  bring("email.email", { email: null }, 1);
  expect(bar.value).toBe("Friday works");
  expect(screen.getByText(goneNotice)).toBeTruthy();
});
