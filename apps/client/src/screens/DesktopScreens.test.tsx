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
import { DesktopScreens } from "./DesktopScreens";

// The figure needs a graphics card and the built figure core.
vi.mock("./AssistantFigure", () => ({ AssistantFigure: () => null }));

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
  const bring = (type: string, body: unknown) =>
    act(() => {
      for (const listener of [...(listeners.get(type) ?? [])])
        listener(body, {});
    });
  return { bridge, sent, bring };
}

const playback = {
  subscribe: () => () => {},
  musicPlayer: () => undefined,
} as unknown as MediaPlayback;

/** The screens, with a page of settings that can stand in front of them. */
function App({ bridge }: { bridge: Bridge }) {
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
          microphoneMute={{ muted, setMuted }}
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
function startCall() {
  const { bridge, sent, bring } = fakeBridge();
  render(<App bridge={bridge} />);
  bring("session.welcome", { device: "d1", person: "p1" });
  bring("assistants.assigned", {
    assistants: [
      { assistant: "a1", name: "Juno", wake_phrases: [] },
      { assistant: "a2", name: "Heem", wake_phrases: [] },
    ],
  });
  press("Talk to Juno");
  return sent;
}

test("the mute of the microphone shows in a call, and its button ends it", () => {
  const sent = startCall();
  const isMuted = () => screen.queryByRole("button", { name: "Muted" }) != null;
  press("The mute key");
  expect(isMuted()).toBe(true);
  press("Muted");
  expect(isMuted()).toBe(false);
  // The app itself tells the server of this mute.
  expect(sent).not.toContain("call.mute");

  // Muted in the call too: unmuting the microphone ends both.
  press("Mute");
  press("The mute key");
  press("The mute key");
  expect(isMuted()).toBe(false);
  // Only the press on Mute was sent: a late unmute could undo a new mute.
  expect(sent.filter((type) => type === "call.mute")).toHaveLength(1);
});

test("a call keeps its Mute and End in another area and in Settings", () => {
  const sent = startCall();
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
