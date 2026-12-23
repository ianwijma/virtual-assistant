// @vitest-environment jsdom

import type { Bridge } from "@heem/bridge";
import {
  CardHost,
  ComposedCard,
  type PlayerItem,
  PlayingRow,
  ReducedMotionProvider,
  useMusicPlayer,
} from "@heem/ui";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  within,
} from "@testing-library/react";
import { afterEach, beforeAll, beforeEach, expect, test, vi } from "vitest";
import { usePlayback } from "./usePlayback";

const relayOrigin = "http://127.0.0.1:4100";
const relay = {
  mediaAddress: async () => `${relayOrigin}/media-key`,
  youtubeAddress: async () => `${relayOrigin}/youtube-key`,
};

/** The page's sound element, played by the test: jsdom plays nothing. */
class FakeAudio extends EventTarget {
  src = "";
  volume = 1;
  duration = Number.NaN;
  readyState = 0;
  paused = true;
  ended = false;
  seeking = false;
  error: unknown = null;
  position = 0;
  blocked = false;
  tell(event: string) {
    act(() => {
      this.dispatchEvent(new Event(event));
    });
  }
  play() {
    if (this.blocked) {
      return Promise.reject(new DOMException("press first", "NotAllowedError"));
    }
    this.paused = false;
    return Promise.resolve();
  }
  pause() {
    if (this.paused) return;
    this.paused = true;
    this.dispatchEvent(new Event("pause"));
  }
  load() {
    this.position = 0;
    this.ended = false;
    this.error = null;
  }
  removeAttribute() {
    this.src = "";
  }
  get currentTime() {
    return this.position;
  }
  set currentTime(seconds: number) {
    this.position = seconds;
    this.seeking = true;
    this.dispatchEvent(new Event("seeking"));
  }
  /** The element has the track and plays it. */
  starts(duration = 200) {
    this.duration = duration;
    this.readyState = 4;
    this.tell("loadedmetadata");
    this.lands();
    this.tell("durationchange");
    this.tell("playing");
  }
  /** The chosen place was found. */
  lands() {
    this.seeking = false;
    this.tell("seeked");
  }
  at(seconds: number) {
    this.position = seconds;
    this.tell("timeupdate");
  }
}

let audio: FakeAudio;

beforeAll(() => {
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

beforeEach(() => {
  audio = new FakeAudio();
  vi.stubGlobal(
    "Audio",
    // Called with `new`: gives the element the test holds.
    function Audio() {
      return audio;
    },
  );
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

const track = (name: string): PlayerItem => ({
  source_id: "home",
  item_id: name,
  title: name,
  media_kind: "audio",
  duration_seconds: 200,
});
const video: PlayerItem = {
  source_id: "tube",
  item_id: "aqz-KE-bpKQ",
  title: "Paper crane",
  media_kind: "video",
};

const playerCard = (cardId: string, items: PlayerItem[]) => ({
  card_id: cardId,
  assistant: "juno",
  a2ui_messages: [
    {
      version: "1.0",
      createSurface: {
        surfaceId: cardId,
        components: [
          {
            id: "root",
            component: "MediaPlayer",
            "@catalogId": "heem.local:cards/1",
            items,
          },
        ],
      },
    },
  ],
});

/** A server that gives each `media.play` a token of its own. */
function fakeServer() {
  const asked: string[] = [];
  const bridge = {
    request: async (_type: string, { item_id }: { item_id: string }) => {
      asked.push(item_id);
      if (item_id === "gone") {
        return { type: "admin.refused", id: 1, body: { reason: "not_found" } };
      }
      const token = asked.length.toString(16).padStart(64, "0");
      return {
        type: "media.play_ready",
        id: 1,
        body: {
          source_id: "home",
          item_id,
          playback:
            item_id === video.item_id
              ? { type: "youtube", video_id: item_id }
              : { type: "stream", stream_url: `/media/stream/${token}` },
          cover_url: null,
        },
      };
    },
  } as unknown as Bridge;
  return { bridge, asked };
}

function App({
  bridge,
  cards,
  closed,
  covered,
  onShowCard,
}: {
  bridge: Bridge;
  cards: ReturnType<typeof playerCard>[];
  /** Another screen is open: Chat is gone. */
  closed?: boolean;
  covered?: boolean;
  onShowCard?: () => void;
}) {
  const { playback } = usePlayback(bridge, relay);
  const musicPlayer = useMusicPlayer(playback);
  return (
    <ReducedMotionProvider reduced>
      {musicPlayer ? (
        <PlayingRow
          playback={playback}
          player={musicPlayer}
          onOpen={(playerId) => {
            playback.showCard(playerId);
            onShowCard?.();
          }}
        />
      ) : null}
      <CardHost parts={{ playback, covered }}>
        {closed
          ? null
          : cards.map((card) => (
              <section key={card.card_id} aria-label={card.card_id}>
                <ComposedCard messages={card.a2ui_messages} />
              </section>
            ))}
      </CardHost>
    </ReducedMotionProvider>
  );
}

const settle = () => act(async () => {});
const card = (name: string) => within(screen.getByLabelText(name));
const button = (name: string) =>
  screen.getByRole<HTMLButtonElement>("button", { name });
/** It takes no press, but it can hold the focus. */
const isOff = (found: HTMLButtonElement) =>
  !found.disabled && found.getAttribute("aria-disabled") === "true";

async function open(cards: ReturnType<typeof playerCard>[]) {
  const server = fakeServer();
  const view = render(<App bridge={server.bridge} cards={cards} />);
  await settle();
  const show = async (changed: {
    cards?: ReturnType<typeof playerCard>[];
    closed?: boolean;
    covered?: boolean;
    onShowCard?: () => void;
  }) => {
    view.rerender(<App bridge={server.bridge} cards={cards} {...changed} />);
    await settle();
  };
  return { ...server, view, show };
}

test("it starts by itself, once, and music goes on when Chat closes", async () => {
  const { asked, show } = await open([playerCard("a", [track("one")])]);
  expect(asked).toEqual(["one"]);
  expect(screen.getByText("Loading")).toBeTruthy();
  audio.starts();
  audio.at(42);
  expect(screen.getByText("Playing, 2:38 left")).toBeTruthy();
  // One item: play or pause alone.
  expect(screen.queryByRole("button", { name: "Next" })).toBeNull();

  await show({ closed: true });
  expect(audio.paused).toBe(false);
  await show({});
  expect(asked).toEqual(["one"]);
  expect(screen.getByText("Playing, 2:38 left")).toBeTruthy();
});

test("Next and Previous, and the next track after the end", async () => {
  const { asked } = await open([
    playerCard("a", [track("one"), track("two"), track("three")]),
  ]);
  audio.starts();
  button("Next").focus();
  await act(async () => button("Next").click());
  expect(asked).toEqual(["one", "two"]);
  // It loads: Next takes no press, and keeps the focus for the next one.
  await act(async () => button("Next").click());
  expect(asked).toEqual(["one", "two"]);
  expect(isOff(button("Next"))).toBe(true);
  expect(document.activeElement).toBe(button("Next"));
  audio.starts();
  audio.position = 200;
  audio.ended = true;
  audio.tell("ended");
  await settle();
  expect(asked).toEqual(["one", "two", "three"]);
  audio.starts();
  // The last one: nothing comes after it.
  expect(isOff(button("Next"))).toBe(true);

  await act(async () => screen.getByText("three").click());
  const sheet = within(screen.getByRole("dialog"));
  const inSheet = (name: string) =>
    sheet.getByRole<HTMLButtonElement>("button", { name });
  expect(isOff(inSheet("Next"))).toBe(true);
  await act(async () => inSheet("Previous").click());
  expect(asked.at(-1)).toBe("two");
});

test("a second player takes over, and the first goes on from where it was", async () => {
  const first = playerCard("a", [track("one")]);
  const second = playerCard("b", [track("two")]);
  const { asked, show } = await open([first]);
  audio.starts();
  audio.at(50);
  await show({ cards: [first, second] });
  audio.starts();
  expect(asked).toEqual(["one", "two"]);
  expect(card("a").getByText("Paused, 2:30 left")).toBeTruthy();
  expect(card("b").getByText(/^Playing/)).toBeTruthy();

  await act(async () =>
    card("a").getByRole("button", { name: "Play" }).click(),
  );
  audio.starts();
  expect(audio.position).toBe(50);
  expect(card("b").getByText(/^Paused/)).toBeTruthy();
});

test("a blocked start leaves the play button waiting", async () => {
  audio.blocked = true;
  await open([playerCard("a", [track("one")])]);
  expect(screen.getByText("Paused, 3:20 left")).toBeTruthy();
  audio.blocked = false;
  await act(async () => button("Play").click());
  audio.starts();
  expect(screen.getByText(/^Playing/)).toBeTruthy();
});

test("while it looks for the chosen place it waits, with the controls off", async () => {
  await open([playerCard("a", [track("one")])]);
  audio.starts();
  await act(async () => screen.getByText("one").click());
  const sheet = within(screen.getByRole("dialog"));
  const time = sheet.getByLabelText<HTMLInputElement>("Time");
  fireEvent.change(time, { target: { value: "150" } });
  expect(audio.position).toBe(150);
  expect(sheet.getByRole("status", { name: "Loading" })).toBeTruthy();
  expect(sheet.getByText("2:30")).toBeTruthy();
  expect(
    isOff(sheet.getByRole<HTMLButtonElement>("button", { name: /Play|Pause/ })),
  ).toBe(true);
  audio.lands();
  expect(screen.getByText("Playing, 0:50 left")).toBeTruthy();
});

test("sound that goes on after a seek shows as playing, also without that event", async () => {
  await open([playerCard("a", [track("one")])]);
  audio.starts();
  await act(async () => screen.getByText("one").click());
  const time = screen.getByLabelText("Time");
  // As WebKit does it: too little sound at the new place, and no `playing`.
  audio.readyState = 2;
  fireEvent.change(time, { target: { value: "150" } });
  audio.lands();
  expect(screen.getByText("Loading")).toBeTruthy();
  audio.at(150.2);
  expect(screen.getByText("Playing, 0:50 left")).toBeTruthy();

  fireEvent.change(time, { target: { value: "20" } });
  audio.lands();
  audio.readyState = 4;
  audio.tell("canplay");
  expect(screen.getByText("Playing, 3:00 left")).toBeTruthy();
});

test("a source that falls back to 0 goes on from the kept place", async () => {
  await open([playerCard("a", [track("one")])]);
  audio.starts();
  audio.at(42);
  await act(async () => button("Pause").click());
  // It lost its source while it stood still.
  audio.at(0);
  expect(screen.getByText("Paused, 2:38 left")).toBeTruthy();
  await act(async () => button("Play").click());
  expect(audio.position).toBe(42);
  audio.lands();
  audio.at(43);

  // It says 0 before it breaks: the new token goes on from the place too.
  audio.position = 0;
  audio.tell("error");
  await settle();
  audio.at(0);
  audio.starts();
  expect(audio.position).toBe(43);
  expect(screen.getByText("Playing, 2:37 left")).toBeTruthy();

  // It never gets there: the place holds until the sound moves on elsewhere.
  const failsToGoBack = () => {
    for (let tries = 0; tries < 5; tries += 1) {
      audio.at(0);
      audio.lands();
    }
    audio.at(0);
    audio.at(0);
  };
  failsToGoBack();
  expect(screen.getByText("Playing, 2:37 left")).toBeTruthy();
  audio.at(1);
  expect(screen.getByText("Playing, 3:19 left")).toBeTruthy();

  // Or until the person goes to the start.
  audio.at(60);
  failsToGoBack();
  expect(screen.getByText("Playing, 2:20 left")).toBeTruthy();
  await act(async () => screen.getByText("one").click());
  fireEvent.change(screen.getByLabelText("Time"), { target: { value: "0" } });
  audio.lands();
  expect(screen.getByText("Playing, 3:20 left")).toBeTruthy();
});

test("a stream that broke gets one new token, and goes on from the same place", async () => {
  const { asked } = await open([playerCard("a", [track("one")])]);
  audio.starts();
  const before = audio.src;
  audio.at(90);
  audio.tell("error");
  await settle();
  expect(asked).toEqual(["one", "one"]);
  expect(audio.src).not.toBe(before);
  expect(audio.src).toMatch(/^http:\/\/127\.0\.0\.1:4100\/media-key\/media\//);
  audio.starts();
  expect(audio.position).toBe(90);

  // It breaks again at once: no second try by itself. The music server is away.
  audio.tell("error");
  await settle();
  expect(asked).toHaveLength(2);
  expect(screen.getByText("Could not play")).toBeTruthy();
  expect(isOff(button("Play"))).toBe(false);

  // It is back: play goes on from the same place.
  await act(async () => button("Play").click());
  audio.starts();
  expect(asked).toHaveLength(3);
  expect(audio.position).toBe(90);
  expect(screen.getByText("Playing, 1:50 left")).toBeTruthy();
});

test("an item that does not exist gives one calm line", async () => {
  await open([playerCard("a", [track("gone"), track("two")])]);
  expect(screen.getByText("Could not play")).toBeTruthy();
  expect(isOff(button("Next"))).toBe(true);
  await act(async () => screen.getByText("gone").click());
  expect(screen.getByText("This cannot be played here.")).toBeTruthy();
});

const playingRow = () => screen.queryByRole("region", { name: "Playing" });

test("the row outside Chat shows from the first sound to the end of the last track", async () => {
  const { show } = await open([playerCard("a", [track("one"), track("two")])]);
  await show({ closed: true });
  // Nothing was heard yet.
  expect(playingRow()).toBeNull();
  audio.starts();
  audio.at(42);
  expect(playingRow()?.textContent).toContain("Playing, 2:38 left");

  await act(async () => button("Pause").click());
  expect(playingRow()?.textContent).toContain("Paused, 2:38 left");
  // The next track loads: the row does not come and go.
  await act(async () => button("Next").click());
  expect(playingRow()?.textContent).toContain("two");
  audio.starts();
  audio.position = 200;
  audio.ended = true;
  audio.tell("ended");
  expect(playingRow()).toBeNull();
});

test("the row stays in Chat when the player's card is gone from it", async () => {
  const { show } = await open([playerCard("a", [track("one")])]);
  audio.starts();
  // Its own card is there.
  expect(playingRow()).toBeNull();
  // The device got another assistant, with a thread of its own.
  await show({ cards: [] });
  expect(playingRow()?.textContent).toContain("one");
  await act(async () => button("Pause").click());
  expect(audio.paused).toBe(true);
  await show({});
  expect(playingRow()).toBeNull();
});

test("a paused row leaves after 10 minutes by the clock, and playing brings it back", async () => {
  vi.useFakeTimers();
  const { show } = await open([playerCard("a", [track("one")])]);
  audio.starts();
  audio.at(42);
  await show({ closed: true });
  const minutes = (count: number) =>
    act(() => vi.advanceTimersByTime(count * 60_000));
  await act(async () => button("Pause").click());
  minutes(9);
  // Playing again ends the wait, and the next pause has its own.
  await act(async () => button("Play").click());
  audio.tell("playing");
  minutes(9);
  await act(async () => button("Pause").click());
  minutes(9);
  expect(playingRow()).not.toBeNull();
  minutes(1);
  expect(playingRow()).toBeNull();

  await show({});
  expect(screen.getByText("Paused, 2:38 left")).toBeTruthy();
  await act(async () => button("Play").click());
  audio.tell("playing");
  expect(audio.position).toBe(42);
  await show({ closed: true });
  expect(playingRow()).not.toBeNull();

  // The computer slept: the clock went on and the timers did not.
  await act(async () => button("Pause").click());
  vi.setSystemTime(Date.now() + 10 * 60_000);
  act(() => {
    document.dispatchEvent(new Event("visibilitychange"));
  });
  expect(playingRow()).toBeNull();
});

test("the row outside Chat is not there for YouTube", async () => {
  const { show } = await open([playerCard("a", [video])]);
  await show({ closed: true });
  expect(playingRow()).toBeNull();
});

test("a touch on the row goes to its card, and opens no sheet there", async () => {
  const scrolledTo: Element[] = [];
  Element.prototype.scrollIntoView = function scrollIntoView(this: Element) {
    scrolledTo.push(this);
  };
  const { show } = await open([
    playerCard("a", [track("one")]),
    playerCard("b", [track("two")]),
  ]);
  audio.starts();
  await show({ closed: true });
  let asked = false;
  await show({
    closed: true,
    onShowCard: () => {
      asked = true;
    },
  });
  await act(async () => screen.getByText("two").click());
  expect(asked).toBe(true);
  await show({});
  await vi.waitFor(() => expect(scrolledTo).toHaveLength(1));
  const second = screen.getByLabelText("b");
  expect(second.contains(scrolledTo[0] ?? null)).toBe(true);
  expect(second.contains(document.activeElement)).toBe(true);
  expect(screen.queryByRole("dialog")).toBeNull();
});

const frame = () => document.querySelector("iframe");
const say = (data: unknown, from: Partial<MessageEventInit> = {}) =>
  act(() => {
    window.dispatchEvent(
      new MessageEvent("message", {
        data,
        origin: relayOrigin,
        source: frame()?.contentWindow,
        ...from,
      }),
    );
  });

test("a YouTube item shows YouTube's player and none of our controls", async () => {
  const { show } = await open([playerCard("a", [video])]);
  expect(frame()?.src).toBe(`${relayOrigin}/youtube-key/youtube/aqz-KE-bpKQ`);
  const sheet = within(screen.getByRole("dialog"));
  expect(
    sheet.getAllByRole("button").map((found) => found.ariaLabel ?? ""),
  ).toEqual(["Close"]);
  expect(sheet.queryByRole("slider")).toBeNull();
  expect(card("a").queryByRole("button", { name: /Play|Pause/ })).toBeNull();

  // Words from elsewhere do not count.
  const error = { message_kind: "youtube_error", error_code: 5 };
  say(error, { origin: "https://example.com" });
  say(error, { source: window });
  expect(frame()).not.toBeNull();

  // Leaving Chat stops it, and it does not start again by itself.
  await show({ closed: true });
  await show({});
  expect(frame()).toBeNull();
  expect(screen.getByText("Closed")).toBeTruthy();
  await act(async () => screen.getByText("Paper crane").click());
  expect(frame()).not.toBeNull();
  await act(async () => button("Close").click());
  expect(frame()).toBeNull();
});

test("Settings in front of the cards stops YouTube, and starts none there", async () => {
  const first = playerCard("a", [video]);
  const second = playerCard("b", [{ ...video, title: "Paper boat" }]);
  const { asked, show } = await open([first]);
  expect(frame()).not.toBeNull();
  await show({ covered: true });
  expect(frame()).toBeNull();
  expect(screen.queryByRole("dialog")).toBeNull();

  await show({ covered: true, cards: [first, second] });
  expect(asked).toHaveLength(1);
  await show({ cards: [first, second] });
  expect(asked).toHaveLength(2);
  expect(frame()?.title).toBe("Paper boat");
});

test("a window that is out of sight when home answers gets no YouTube", async () => {
  const server = fakeServer();
  const seen = vi.spyOn(document, "visibilityState", "get");
  render(<App bridge={server.bridge} cards={[playerCard("a", [video])]} />);
  expect(server.asked).toHaveLength(1);
  seen.mockReturnValue("hidden");
  await settle();
  expect(frame()).toBeNull();
  expect(screen.getByText("Closed")).toBeTruthy();
  seen.mockRestore();
});

test("music that takes over closes the sheet of the video", async () => {
  const film = playerCard("a", [video]);
  const { show } = await open([film]);
  expect(screen.getByRole("dialog")).toBeTruthy();
  await show({ cards: [film, playerCard("b", [track("one")])] });
  expect(frame()).toBeNull();
  expect(screen.queryByRole("dialog")).toBeNull();
});

test.each([2, 5, 100, 101, 150, 153])(
  "YouTube's error %i takes the frame away",
  async (error_code) => {
    await open([playerCard("a", [video])]);
    say({ message_kind: "youtube_error", error_code });
    expect(frame()).toBeNull();
    expect(screen.getByText("This cannot be played here.")).toBeTruthy();
  },
);

test("a YouTube player that says nothing for 15 seconds is taken away", async () => {
  vi.useFakeTimers();
  await open([playerCard("a", [video])]);
  await settle();
  expect(frame()).not.toBeNull();
  act(() => vi.advanceTimersByTime(15_000));
  expect(frame()).toBeNull();
  expect(screen.getByText("This cannot be played here.")).toBeTruthy();
});
