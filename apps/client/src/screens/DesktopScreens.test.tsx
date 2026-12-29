// @vitest-environment jsdom

import type { Bridge } from "@heem/bridge";
import { type MediaPlayback, ReducedMotionProvider } from "@heem/ui";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { useState } from "react";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { onDevice } from "../platform/platform.fake";
import { DesktopScreens } from "./DesktopScreens";

// The figure needs a graphics card and the built figure core.
vi.mock("./AssistantFigure", () => ({ AssistantFigure: () => null }));
const wrapper = onDevice();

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

type Listener = (body: unknown, envelope: { re?: number }) => void;

/** A bridge that records what is sent and lets a test bring a message. */
function fakeBridge() {
  const sent: string[] = [];
  const listeners = new Map<string, Set<Listener>>();
  const bridge = {
    send: (type: string) => sent.push(type),
    request: () => new Promise(() => {}),
    on: (type: string, listener: Listener) => {
      const all = listeners.get(type) ?? new Set();
      listeners.set(type, all.add(listener));
      return () => all.delete(listener);
    },
  } as unknown as Bridge;
  const bring = (type: string, body: unknown, envelope: { re?: number } = {}) =>
    act(() => {
      for (const listener of [...(listeners.get(type) ?? [])])
        listener(body, envelope);
    });
  return { bridge, sent, bring };
}

const playback = {
  subscribe: () => () => {},
  musicPlayer: () => undefined,
} as unknown as MediaPlayback;

/** The screens, with a page of settings that can stand in front of them. */
function App({
  bridge,
  setConversationMuted,
}: {
  bridge: Bridge;
  setConversationMuted?: (muted: boolean) => void;
}) {
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [live, setLive] = useState(false);
  const [place, setPlace] = useState<HTMLElement | null>(null);
  const [muted, setMuted] = useState(false);
  return (
    <ReducedMotionProvider reduced>
      <button type="button" onClick={() => setMuted(!muted)}>
        The mute key
      </button>
      <div hidden={settingsOpen}>
        <DesktopScreens
          bridge={bridge}
          startArea="assistant"
          microphoneMute={{ muted, setMuted, setConversationMuted }}
          playback={playback}
          onCard={() => {}}
          onOpenPlayer={() => {}}
          onOpenSettings={() => setSettingsOpen(true)}
          covered={settingsOpen}
          coveredCallPlace={place}
          onLiveChange={setLive}
          onUncover={() => setSettingsOpen(false)}
        />
      </div>
      {settingsOpen ? (
        <main>
          The settings page
          {live ? <div ref={setPlace} /> : null}
        </main>
      ) : null}
    </ReducedMotionProvider>
  );
}

const press = (name: string) =>
  fireEvent.click(screen.getByRole("button", { name }));

/** The screens of a signed-in person, with a call to Juno on. */
function startCall(setConversationMuted?: (muted: boolean) => void) {
  const { bridge, sent, bring } = fakeBridge();
  render(<App bridge={bridge} setConversationMuted={setConversationMuted} />, {
    wrapper,
  });
  bring("session.welcome", { device: "d1", person: "p1" });
  bring("assistants.assigned", {
    assistants: [
      { assistant: "a1", name: "Juno", wake_phrases: [] },
      { assistant: "a2", name: "Heem", wake_phrases: [] },
    ],
  });
  press("Talk to Juno");
  return { sent, bring };
}

test("the app tells the server of a mute, and the call shows what the server says", () => {
  const asked: boolean[] = [];
  const { sent, bring } = startCall((muted) => asked.push(muted));
  const isMuted = () => screen.queryByRole("button", { name: "Muted" }) != null;
  const serverSays = (muted: boolean) =>
    bring("voice.state", { state: "listening", muted });
  // The microphone's own mute shows at once, and the button of the call ends it.
  press("The mute key");
  expect(isMuted()).toBe(true);
  press("Muted");
  expect(isMuted()).toBe(false);
  expect(asked).toEqual([]);

  // The call's own mute shows once the server has it, not before.
  press("Mute");
  expect(asked).toEqual([true]);
  expect(isMuted()).toBe(false);
  serverSays(true);
  expect(isMuted()).toBe(true);
  press("Muted");
  expect(asked).toEqual([true, false]);
  serverSays(false);
  expect(isMuted()).toBe(false);
  // A second sender could undo a newer mute with an older unmute.
  expect(sent).not.toContain("call.mute");
});

test("a call keeps its Mute and End in another area and in Settings", () => {
  const { sent } = startCall();
  press("Show the side bar");
  press("Timeline");
  press("Mute");
  press("Settings");
  expect(screen.getByRole("main").textContent).toContain("Juno");
  press("End");
  expect(sent.filter((type) => type.startsWith("call."))).toEqual([
    "call.start",
    "call.mute",
    "call.end",
  ]);
  expect(screen.queryByRole("button", { name: "End" })).toBeNull();
});

test("an assistant with its own window has no area here, and Chat starts there", () => {
  const { bridge, sent, bring } = fakeBridge();
  const opened: (boolean | undefined)[] = [];
  const assistantWindow = {
    open: (start?: boolean) => void opened.push(start),
  };
  render(
    <ReducedMotionProvider reduced>
      <DesktopScreens
        bridge={bridge}
        startArea="chat"
        assistantWindow={assistantWindow}
        playback={playback}
        onCard={() => {}}
        onOpenPlayer={() => {}}
      />
    </ReducedMotionProvider>,
    { wrapper },
  );
  bring("session.welcome", { device: "d1", person: "p1" });
  bring("assistants.assigned", {
    assistants: [{ assistant: "a1", name: "Juno", wake_phrases: [] }],
  });
  expect(screen.queryByRole("button", { name: "Assistant" })).toBeNull();
  // A conversation of the other window: no other assistant can be picked here
  // until it is over, also when its end answers a message of that window.
  bring("assistants.assigned", {
    assistants: [
      { assistant: "a1", name: "Juno", wake_phrases: [] },
      { assistant: "a2", name: "Heem", wake_phrases: [] },
    ],
  });
  const canPick = () =>
    screen.queryAllByRole("button", { name: "Juno" }).length > 0;
  expect(canPick()).toBe(true);
  bring("voice.text", {
    line: 1,
    from: "heard",
    append: "Hello",
    done: true,
    assistant: "a1",
  });
  expect(canPick()).toBe(false);
  bring("voice.closed", {}, { re: 1_000_001 });
  expect(canPick()).toBe(true);

  press("Start a conversation");
  expect(opened).toEqual([true]);
  expect(sent).not.toContain("call.start");
});
