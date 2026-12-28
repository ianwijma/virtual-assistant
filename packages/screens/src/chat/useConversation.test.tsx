// @vitest-environment jsdom

import type { Bridge } from "@heem/bridge";
import { CardHost, ReducedMotionProvider } from "@heem/ui";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { ChatScreen } from "./ChatScreen";
import type { ConversationPeer, PeerMessage } from "./conversationPeer";
import { useConversation } from "./useConversation";

const basicId =
  "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json";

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

/** A bridge that records what is sent and lets a test bring a message. */
function fakeBridge() {
  const sent: [string, unknown][] = [];
  const listeners = new Map<
    string,
    ((body: unknown, envelope: unknown) => void)[]
  >();
  const bridge = {
    send: (type: string, body: unknown) => sent.push([type, body]),
    on: (type: string, listener: (body: unknown) => void) => {
      listeners.set(type, [...(listeners.get(type) ?? []), listener]);
      // As the real bridge: a listener that stopped hears nothing more.
      return () => {
        const others = listeners.get(type)?.filter((one) => one !== listener);
        listeners.set(type, others ?? []);
      };
    },
  } as unknown as Bridge;
  // The id of a sent message is its place in `sent`, counted from 1.
  const bring = (type: string, body: unknown, re?: number) =>
    act(() => {
      for (const listener of listeners.get(type) ?? []) {
        listener(body, { type, id: 1, re, body });
      }
    });
  return { bridge, sent, bring };
}

const composed = {
  card_id: "card-1",
  assistant: "juno",
  a2ui_messages: [
    {
      version: "1.0",
      createSurface: {
        surfaceId: "card-1",
        components: [
          { id: "root", component: "Column", children: ["name", "send"] },
          {
            id: "name",
            component: "TextField",
            label: "Name",
            value: { "@path": "/name" },
          },
          {
            id: "send",
            component: "Button",
            child: "words",
            action: { event: { name: "save" } },
          },
          { id: "words", component: "Text", text: "Save" },
        ].map((component) => ({ ...component, "@catalogId": basicId })),
        dataModel: { name: "" },
      },
    },
  ],
};

function Chat({
  bridge,
  open,
  connected,
  assistantId = "juno",
  peer,
  signIn,
}: {
  bridge: Bridge;
  open: boolean;
  connected?: boolean;
  assistantId?: string;
  peer?: ConversationPeer;
  signIn?: string;
}) {
  const { entries, sendTyped } = useConversation(
    bridge,
    assistantId,
    connected,
    undefined,
    { peer, signIn },
  );
  return (
    <ReducedMotionProvider reduced>
      {open ? (
        <ChatScreen
          assistantName="Juno"
          entries={entries}
          widthClass="wide"
          conversations={[]}
          onSend={sendTyped}
        />
      ) : null}
    </ReducedMotionProvider>
  );
}

const nameField = () => screen.findByLabelText<HTMLInputElement>("Name");

test("the button to a page stands under the answer once it is complete", async () => {
  const { bridge, bring } = fakeBridge();
  const onOpenPanelPage = vi.fn(async () => "It could not be opened.");
  function Entries() {
    const { entries } = useConversation(bridge, "juno", true, undefined, {
      onOpenPanelPage,
    });
    return entries.map((entry) => (
      <div key={entry.id} data-testid="entry">
        {entry.kind === "card" ? entry.card : null}
        {entry.kind === "message" ? entry.text : null}
      </div>
    ));
  }
  render(
    <ReducedMotionProvider reduced>
      <Entries />
    </ReducedMotionProvider>,
  );
  const shown = () =>
    screen.queryAllByTestId("entry").map((entry) => entry.textContent);
  const say = (line: number, from: string, append: string, done = true) =>
    bring("voice.text", { line, from, append, done, assistant: "juno" });
  say(1, "typed", "How do I add a voice?");
  bring("help.page_offered", {
    assistant: "juno",
    page_name: "AI providers",
    page_address: "ai-providers",
  });
  say(2, "assistant", "On the page", false);
  expect(shown()).toEqual(["How do I add a voice?", "On the page"]);
  say(2, "assistant", " AI providers.");
  // Only the answer it is about has it.
  say(3, "typed", "Thanks");
  say(4, "assistant", "Sure.");
  expect(shown()).toEqual([
    "How do I add a voice?",
    "On the page AI providers.",
    "Open AI providers",
    "Thanks",
    "Sure.",
  ]);
  // A turn that ended without its answer leaves nothing for the next words.
  for (const [ending, body] of [
    ["voice.state", { state: "idle" }],
    ["voice.closed", {}],
  ] as const) {
    say(5, "typed", "And a room?");
    bring("help.page_offered", {
      assistant: "juno",
      page_name: "Devices",
      page_address: "devices",
    });
    bring(ending, body);
    say(6, "assistant", "Your timer is done.");
    expect(shown().at(-1)).toBe("Your timer is done.");
  }
  fireEvent.click(screen.getByRole("button", { name: "Open AI providers" }));
  expect(onOpenPanelPage).toHaveBeenCalledWith("ai-providers");
  expect(await screen.findByText("It could not be opened.")).toBeTruthy();
});

test("what stands on a card that is not sent goes before the next words, but no password", async () => {
  const { bridge, sent, bring } = fakeBridge();
  render(<Chat bridge={bridge} open />);
  bring("a2ui.card", composed);
  fireEvent.change(await nameField(), { target: { value: "Ada" } });
  const words = screen.getByPlaceholderText("Message Juno");
  const say = (text: string) => {
    fireEvent.change(words, { target: { value: text } });
    fireEvent.keyDown(words, { key: "Enter" });
  };
  say("Use this name");
  await waitFor(() => expect(sent).toHaveLength(2));
  expect(sent.map(([type]) => type)).toEqual(["a2ui.entered", "voice.typed"]);
  expect(sent[0]?.[1]).toEqual({
    card_id: "card-1",
    assistant: "juno",
    entered_values: { name: "Ada" },
  });

  const [message] = composed.a2ui_messages;
  const { createSurface } = message as (typeof composed.a2ui_messages)[0];
  bring("a2ui.card", {
    ...composed,
    card_id: "card-2",
    a2ui_messages: [
      {
        ...message,
        createSurface: {
          ...createSurface,
          surfaceId: "card-2",
          components: createSurface.components.map((part) =>
            part.id === "name"
              ? { ...part, label: "Password", variant: "obscured" }
              : part,
          ),
        },
      },
    ],
  });
  fireEvent.change(await screen.findByLabelText("Password"), {
    target: { value: "secret" },
  });
  say("Go on");
  await waitFor(() => expect(sent).toHaveLength(3));
  expect(JSON.stringify(sent)).not.toContain("secret");
});

test("a card is answered once: no line for the person, and it is switched off", async () => {
  const { bridge, sent, bring } = fakeBridge();
  const view = render(<Chat bridge={bridge} open={false} />);
  // It comes while Chat is closed, and what is entered outlives closing Chat.
  bring("voice.text", {
    line: 1,
    from: "assistant",
    append: "Who?",
    done: true,
  });
  bring("a2ui.card", composed);
  view.rerender(<Chat bridge={bridge} open />);
  fireEvent.change(await nameField(), { target: { value: " Ada " } });
  view.rerender(<Chat bridge={bridge} open={false} />);
  view.rerender(<Chat bridge={bridge} open />);
  expect((await nameField()).value).toBe(" Ada ");

  const save = screen.getByRole("button", { name: "Save" });
  fireEvent.click(save);
  fireEvent.click(save);
  await waitFor(() => expect(sent).toHaveLength(1));
  expect(sent[0]).toEqual([
    "a2ui.answer",
    {
      card_id: "card-1",
      assistant: "juno",
      action_name: "save",
      action_values: {},
      entered_values: { name: " Ada " },
    },
  ]);
  expect((await nameField()).disabled).toBe(true);

  // Refused: one line, and it can be used again.
  bring("a2ui.answer_result", { card_id: "card-1", outcome: "busy" });
  expect((await nameField()).disabled).toBe(false);
  expect(screen.getByRole("alert").textContent).toContain("Try again");

  fireEvent.click(screen.getByRole("button", { name: "Save" }));
  await waitFor(() => expect(sent).toHaveLength(2));
  bring("a2ui.answer_result", { card_id: "card-1", outcome: "accepted" });
  bring("voice.text", {
    line: 3,
    from: "assistant",
    append: "Thanks",
    done: true,
  });
  expect((await nameField()).disabled).toBe(true);
  expect((await nameField()).value).toBe(" Ada ");
  expect(screen.queryByRole("alert")).toBeNull();
  const bubbles = [...view.container.querySelectorAll("[data-side]")];
  expect(bubbles.map((bubble) => bubble.textContent)).toEqual([
    "Who?",
    "Thanks",
  ]);
});

/** A card that is one timer, or a timer beside other parts. */
function timerCard(cardId: string, ...others: Record<string, unknown>[]) {
  const timer = {
    id: others.length > 0 ? "timer" : "root",
    component: "TimerCard",
    timer_id: cardId,
    "@catalogId": "heem.local:cards/1",
  };
  const beside = others.map((part, index) => ({
    id: `part_${index}`,
    "@catalogId": basicId,
    ...part,
  }));
  const root = {
    id: "root",
    component: "Column",
    children: ["timer", ...beside.map((part) => part.id)],
    "@catalogId": basicId,
  };
  return {
    card_id: cardId,
    assistant: "juno",
    a2ui_messages: [
      {
        version: "1.0",
        createSurface: {
          surfaceId: cardId,
          components: others.length > 0 ? [root, timer, ...beside] : [timer],
          dataModel: {},
        },
      },
    ],
  };
}

const drawnHere = {
  householdCard: ({ entryId, large }: { entryId: string; large: boolean }) => (
    <label>
      {`${entryId} ${large ? "large" : "row"}`}
      <input type="text" />
    </label>
  ),
};

test("a card that was asked for is large until its time in sight is over", async () => {
  vi.useFakeTimers();
  try {
    const { bridge, bring } = fakeBridge();
    const chat = (open: boolean) => (
      <CardHost parts={drawnHere}>
        <Chat bridge={bridge} open={open} />
      </CardHost>
    );
    const view = render(chat(false));
    const wait = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));
    bring("a2ui.card", timerCard("pasta"));
    // Nobody sees it: the time stands still.
    await wait(30_000);
    view.rerender(chat(true));
    await wait(6_000);
    view.rerender(chat(false));
    await wait(30_000);
    view.rerender(chat(true));
    await wait(3_000);
    expect(screen.getByText("pasta large")).toBeTruthy();
    // A touch starts the time again.
    fireEvent.pointerDown(screen.getByText("pasta large"));
    fireEvent.pointerUp(screen.getByText("pasta large"));
    await wait(9_000);
    expect(screen.getByText("pasta large")).toBeTruthy();
    // So do words that are not sent yet, for as long as they stand there.
    const field = screen.getByLabelText<HTMLInputElement>("pasta large");
    field.focus();
    fireEvent.change(field, { target: { value: "mil" } });
    await wait(60_000);
    expect(screen.getByText("pasta large")).toBeTruthy();
    field.blur();
    await wait(1_000);
    expect(screen.getByText("pasta row")).toBeTruthy();

    // Only the newest is large, and one that holds a question never is.
    bring("a2ui.card", timerCard("eggs"));
    expect(screen.getByText("eggs large")).toBeTruthy();
    bring(
      "a2ui.card",
      timerCard("tea", {
        component: "TextField",
        label: "Name",
        value: { "@path": "/name" },
      }),
    );
    await wait(0);
    expect(screen.getByText("eggs row")).toBeTruthy();
    expect(screen.getByText("tea row")).toBeTruthy();

    // One with words that are not sent stays large beside the new one, until
    // they are gone.
    bring("a2ui.card", timerCard("rice"));
    const typedIn = screen.getByLabelText<HTMLInputElement>("rice large");
    typedIn.focus();
    fireEvent.change(typedIn, { target: { value: "bas" } });
    bring("a2ui.card", timerCard("soup"));
    await wait(5_000);
    expect(screen.getByText("rice large")).toBeTruthy();
    expect(screen.getByText("soup large")).toBeTruthy();
    expect(typedIn.value).toBe("bas");
    fireEvent.change(typedIn, { target: { value: "" } });
    await wait(300);
    expect(screen.getByText("rice row")).toBeTruthy();
    expect(screen.getByText("soup large")).toBeTruthy();
  } finally {
    vi.useRealTimers();
  }
});

const values = (update_id: string, card_id = "card-1") => ({
  update_id,
  card_id,
  a2ui_messages: [
    {
      version: "1.0",
      updateDataModel: { surfaceId: card_id, path: "/name", value: "Sam" },
    },
  ],
  expires_after_ms: 5_000,
});

test("new values wait for a finger, for a field in use, and not for ever", async () => {
  vi.useFakeTimers({ toFake: ["performance"] });
  try {
    const { bridge, sent, bring } = fakeBridge();
    const view = render(<Chat bridge={bridge} open />);
    const isAtEnd = () => {
      const words = view.container.textContent ?? "";
      return words.indexOf("Who is it?") < words.indexOf("Save");
    };
    bring("a2ui.card", composed);
    const field = await nameField();
    bring("voice.text", {
      line: 1,
      from: "assistant",
      done: true,
      append: "Who is it?",
    });

    // Held while something is pressed, and too late when it is let go.
    fireEvent.pointerDown(field, { pointerId: 1 });
    bring("a2ui.values", values("u1"));
    expect(sent).toEqual([]);
    vi.advanceTimersByTime(6_000);
    fireEvent.pointerUp(field, { pointerId: 1 });
    await waitFor(() =>
      expect(sent).toEqual([
        ["a2ui.values_result", { update_id: "u1", shown: false }],
      ]),
    );
    expect(field.value).toBe("");

    // In time they show, and the card moves once its field is left.
    field.focus();
    fireEvent.pointerDown(field, { pointerId: 2 });
    bring("a2ui.values", values("u2"));
    fireEvent.pointerUp(field, { pointerId: 2 });
    await waitFor(() => expect(field.value).toBe("Sam"));
    expect(isAtEnd()).toBe(false);
    expect(document.activeElement).toBe(field);
    field.blur();
    await waitFor(() => expect(isAtEnd()).toBe(true));

    // A press right after it was meant for what stood there before.
    await press("Save");
    expect(sent).toHaveLength(2);
    vi.advanceTimersByTime(1_000);
    await press("Save");
    expect(sent[2]?.[0]).toBe("a2ui.answer");
  } finally {
    vi.useRealTimers();
  }
});

/** The two windows of a computer: each hears what the server says. */
function openTwoWindows() {
  const listeners = {
    owner: new Set<(message: PeerMessage) => void>(),
    mirror: new Set<(message: PeerMessage) => void>(),
  };
  const peerOf = (role: "owner" | "mirror"): ConversationPeer => ({
    role,
    // As between windows: later, and in order.
    send: (message) =>
      queueMicrotask(() =>
        act(() => {
          const other = role === "owner" ? "mirror" : "owner";
          for (const listener of [...listeners[other]]) listener(message);
        }),
      ),
    on: (listener) => {
      listeners[role].add(listener);
      return () => listeners[role].delete(listener);
    },
    isThere: async () => true,
  });
  const open = (role: "owner" | "mirror") => {
    const fake = fakeBridge();
    const peer = peerOf(role);
    const page = (signIn: string) => (
      <Chat bridge={fake.bridge} open peer={peer} signIn={signIn} />
    );
    const view = render(page("d1 ada"));
    return {
      ...fake,
      window: within(view.container),
      signInAs: (signIn: string) => view.rerender(page(signIn)),
      /** The page hangs: it hears nothing until it is given back. */
      hang: () => {
        const heard = [...listeners[role]];
        listeners[role].clear();
        return () => {
          for (const listener of heard) listeners[role].add(listener);
        };
      },
    };
  };
  const owner = open("owner");
  const mirror = open("mirror");
  const bring = (type: string, body: unknown) => {
    owner.bring(type, body);
    mirror.bring(type, body);
  };
  return { owner, mirror, bring };
}

test("a card pressed in the mirror is answered by the owner, once, and is off in both", async () => {
  const { owner, mirror, bring } = openTwoWindows();
  bring("a2ui.card", composed);
  const saveOf = ({ window }: typeof owner) =>
    window.findByRole<HTMLButtonElement>("button", { name: "Save" });
  const name = await mirror.window.findByLabelText<HTMLInputElement>("Name");
  fireEvent.change(name, { target: { value: "Ada" } });
  fireEvent.click(await saveOf(mirror));
  await waitFor(() => expect(owner.sent).toHaveLength(1));
  expect(owner.sent[0]).toEqual([
    "a2ui.answer",
    {
      card_id: "card-1",
      assistant: "juno",
      action_name: "save",
      action_values: {},
      entered_values: { name: "Ada" },
    },
  ]);
  // The server's result comes to the window that asked.
  owner.bring("a2ui.answer_result", {
    card_id: "card-1",
    outcome: "accepted",
  });
  for (const one of [owner, mirror])
    await waitFor(async () =>
      expect(
        (await one.window.findByLabelText<HTMLInputElement>("Name")).disabled,
      ).toBe(true),
    );
  expect(mirror.sent).toEqual([]);
  expect(owner.sent).toHaveLength(1);
});

test("a press that the owner does not take is not sent, and can be pressed again", async () => {
  const { owner, mirror, bring } = openTwoWindows();
  bring("a2ui.card", composed);
  const save = await mirror.window.findByRole<HTMLButtonElement>("button", {
    name: "Save",
  });
  vi.useFakeTimers();
  try {
    const comesBack = owner.hang();
    fireEvent.click(save);
    // It waits, and a second press does nothing.
    fireEvent.click(save);
    expect(mirror.window.queryByRole("alert")).toBeNull();
    await act(async () => vi.advanceTimersByTime(3_000));
    expect(mirror.window.getByRole("alert").textContent).toBe(
      "Not sent. Try again.",
    );
    expect(owner.sent).toEqual([]);
    comesBack();
  } finally {
    vi.useRealTimers();
  }
  fireEvent.click(mirror.window.getByRole("button", { name: "Save" }));
  await waitFor(() => expect(owner.sent).toHaveLength(1));
  expect(owner.sent[0]?.[0]).toBe("a2ui.answer");
  await act(async () => {});
  expect(mirror.window.queryByRole("alert")).toBeNull();
});

test("a press on a card of an earlier sign-in does nothing in the owner", async () => {
  const { owner, mirror, bring } = openTwoWindows();
  bring("a2ui.card", composed);
  const save = await mirror.window.findByRole("button", { name: "Save" });
  owner.signInAs("d1 bob");
  await act(async () => {});
  expect(owner.window.queryByRole("button", { name: "Save" })).toBeNull();
  // The other window did not hear of it yet.
  fireEvent.click(save);
  await act(async () => {});
  expect(owner.sent).toEqual([]);
  expect(owner.window.queryByRole("button", { name: "Save" })).toBeNull();
  // Once it does, the card is gone there too.
  mirror.signInAs("d1 bob");
  await act(async () => {});
  expect(mirror.window.queryByRole("button", { name: "Save" })).toBeNull();
});

test("new values wait for a finger in the other window, and are told once", async () => {
  vi.useFakeTimers({ toFake: ["performance"] });
  try {
    const { owner, mirror, bring } = openTwoWindows();
    bring("a2ui.card", composed);
    const fieldOf = ({ window }: typeof owner) =>
      window.findByLabelText<HTMLInputElement>("Name");
    const held = await fieldOf(mirror);
    fireEvent.pointerDown(held, { pointerId: 1 });
    bring("a2ui.values", values("u1"));
    await act(async () => {});
    expect(owner.sent).toEqual([]);
    expect((await fieldOf(owner)).value).toBe("");

    fireEvent.pointerUp(held, { pointerId: 1 });
    for (const one of [owner, mirror])
      await waitFor(async () => expect((await fieldOf(one)).value).toBe("Sam"));
    expect(owner.sent).toEqual([
      ["a2ui.values_result", { update_id: "u1", shown: true }],
    ]);
    expect(mirror.sent).toEqual([]);
  } finally {
    vi.useRealTimers();
  }
});

test("new values replace what was entered and move the card to the end", async () => {
  const { bridge, sent, bring } = fakeBridge();
  const view = render(<Chat bridge={bridge} open />);
  const answer = { line: 1, from: "assistant", done: true };
  bring("a2ui.card", composed);
  bring("voice.text", { ...answer, append: "Who is it?" });
  fireEvent.change(await nameField(), { target: { value: "Ada" } });
  bring("a2ui.values", values("u1"));
  await waitFor(async () => expect((await nameField()).value).toBe("Sam"));
  expect(sent).toEqual([
    ["a2ui.values_result", { update_id: "u1", shown: true }],
  ]);
  const words = view.container.textContent ?? "";
  expect(words.indexOf("Who is it?")).toBeLessThan(words.indexOf("Save"));

  // It is still there when Chat opens again, and it is what is answered.
  view.rerender(<Chat bridge={bridge} open={false} />);
  view.rerender(<Chat bridge={bridge} open />);
  expect((await nameField()).value).toBe("Sam");
  await press("Save");
  expect(sent[1]?.[1]).toMatchObject({ entered_values: { name: "Sam" } });

  // An answer is on its way, and a card that is not here.
  bring("a2ui.values", values("u2"));
  bring("a2ui.values", values("u3", "gone"));
  expect(sent.slice(2)).toEqual([
    ["a2ui.values_result", { update_id: "u2", shown: false }],
    ["a2ui.values_result", { update_id: "u3", shown: false }],
  ]);
});

const press = (name: string) =>
  act(async () => screen.getByRole("button", { name }).click());
const line = () => screen.queryByRole("alert")?.textContent;

test("another assistant's card shows, and is answered to that assistant", async () => {
  const { bridge, sent, bring } = fakeBridge();
  render(<Chat bridge={bridge} open />);
  bring("a2ui.card", { ...composed, assistant: "mira" });
  await nameField();
  await press("Save");
  expect(sent).toMatchObject([["a2ui.answer", { assistant: "mira" }]]);
});

test("an answer stays with its assistant when another one is picked meanwhile", () => {
  const { bridge, bring } = fakeBridge();
  const view = render(<Chat bridge={bridge} open />);
  const typed = { line: 1, from: "typed", append: "Hi", done: true };
  const answer = { line: 2, from: "assistant", assistant: "juno" };
  bring("voice.text", { ...typed, assistant: "juno" });
  bring("voice.text", { ...answer, append: "One, ", done: false });
  view.rerender(<Chat bridge={bridge} open assistantId="mira" />);
  bring("voice.text", { ...answer, append: "two, ", done: false });
  bring("a2ui.card", composed);
  expect(screen.queryByText(/two/)).toBeNull();
  expect(screen.queryByLabelText("Name")).toBeNull();
  // Words with the new one do not take the answer that still comes in.
  bring("voice.text", { ...answer, append: "Mine", assistant: "mira" });
  expect(screen.getByText("Mine")).toBeTruthy();
  view.rerender(<Chat bridge={bridge} open />);
  bring("voice.text", { ...answer, append: "three.", done: true });
  expect(screen.getByText("One, two, three.")).toBeTruthy();
});

test("an answer nobody typed for is kept until its assistant is shown", () => {
  const { bridge, bring } = fakeBridge();
  const view = render(<Chat bridge={bridge} open />);
  const answer = { line: 4, from: "assistant", assistant: "juno" };
  const typed = { from: "typed", assistant: "mira", append: "Hi", done: true };
  // As after an approval: only the assistant's own line comes.
  bring("voice.text", { ...answer, append: "One, ", done: false });
  view.rerender(<Chat bridge={bridge} open assistantId="mira" />);
  bring("voice.text", { ...typed, line: 1 });
  bring("voice.text", { ...answer, append: "two.", done: true });
  bring("voice.text", { ...typed, line: 3 });
  view.rerender(<Chat bridge={bridge} open />);
  expect(screen.getByText("One, two.")).toBeTruthy();
});

test("a result settles its card while another assistant's Chat is open", async () => {
  const { bridge, bring } = fakeBridge();
  const view = render(<Chat bridge={bridge} open />);
  bring("a2ui.card", composed);
  await nameField();
  await press("Save");
  // The other conversation has no line and no card yet.
  view.rerender(<Chat bridge={bridge} open assistantId="mira" />);
  expect(screen.queryByLabelText("Name")).toBeNull();
  bring("a2ui.answer_result", { card_id: "card-1", outcome: "busy" }, 1);
  view.rerender(<Chat bridge={bridge} open />);
  expect((await nameField()).disabled).toBe(false);
  expect(line()).toContain("Try again");
});

test("offline at the press: nothing is sent, and the card can be used", async () => {
  const { bridge, sent, bring } = fakeBridge();
  render(<Chat bridge={bridge} open connected={false} />);
  bring("a2ui.card", composed);
  await nameField();
  await press("Save");
  expect(sent).toHaveLength(0);
  expect(line()).toBe("Not sent. Try again.");
  expect((await nameField()).disabled).toBe(false);
});

test("without a result the card stays as it was sent, and sends the same again", async () => {
  const { bridge, sent, bring } = fakeBridge();
  render(<Chat bridge={bridge} open />);
  bring("a2ui.card", composed);
  const name = await nameField();
  fireEvent.change(name, { target: { value: "Ada" } });
  vi.useFakeTimers();
  try {
    await press("Save");
    expect(line()).toBeUndefined();
    act(() => vi.advanceTimersByTime(30_000));
  } finally {
    vi.useRealTimers();
  }
  expect(line()).toBe("No reply from home yet.");
  expect(name.disabled).toBe(true);

  await press("Try again");
  expect(sent).toHaveLength(2);
  expect(sent[1]).toEqual(sent[0]);
  // The second is refused, but the first may still be taken: it stays locked.
  bring("a2ui.answer_result", { card_id: "card-1", outcome: "busy" }, 2);
  expect(line()).toBe("No reply from home yet.");
  expect(name.disabled).toBe(true);

  // A lost connection leaves it so too, and a late result still counts.
  await press("Try again");
  bring("session.connect_failed", {});
  expect(name.disabled).toBe(true);
  bring("a2ui.answer_result", { card_id: "card-1", outcome: "accepted" }, 1);
  expect(line()).toBeUndefined();
  expect(screen.queryByRole("button", { name: "Try again" })).toBeNull();
  expect(name.disabled).toBe(true);
  expect(name.value).toBe("Ada");
});
