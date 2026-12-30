// @vitest-environment jsdom

import { createBridge } from "@heem/bridge";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { useEffect } from "react";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { useBannerRoom } from "../layout/NarrowPage";
import { AdminReach, useRefreshCount } from "./AdminReach";
import { AdminWaitLine } from "./AdminWaitLine";
import { AwayFrame } from "./AwayFrame";
import { fakeCore } from "./fakeCore";
import { QuietProvider, useQuiet } from "./QuietProvider";
import { QuietTop } from "./QuietTop";
import { askInBackground, askWithLimit } from "./waits";
import { onWelcome } from "./welcome";

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

// jsdom has no matchMedia; the components ask for it.
beforeAll(() => {
  window.matchMedia = (query: string) =>
    ({
      matches: false,
      media: query,
      addEventListener: () => {},
      removeEventListener: () => {},
    }) as unknown as MediaQueryList;
});

function Probe() {
  const quiet = useQuiet();
  return (
    <>
      <QuietTop />
      <output data-testid="count">{quiet.waitingCount ?? "none"}</output>
      <output data-testid="list">
        {quiet.isWaiting((key) => key === "list:g") ? "marked" : "unmarked"}
      </output>
    </>
  );
}

test("a change made while home is reached is never marked", async () => {
  const core = fakeCore();
  render(
    <QuietProvider bridge={core.bridge}>
      <Probe />
    </QuietProvider>,
  );
  await core.start();
  await core.keep("list:g");
  expect(screen.getByTestId("list").textContent).toBe("unmarked");
  expect(screen.getByTestId("count").textContent).toBe("none");
  expect(screen.queryByRole("progressbar")).toBeNull();
});

test("what the device does by itself is not counted", async () => {
  const core = fakeCore();
  render(
    <QuietProvider bridge={core.bridge}>
      <Probe />
    </QuietProvider>,
  );
  await core.stop();
  await core.keep("clipboard:c", "clipboard.copied");
  await core.keep("timer:t", "timer.rang_on_device");
  expect(screen.getByTestId("count").textContent).toBe("none");
  await core.keep("list:g");
  expect(screen.getByTestId("count").textContent).toBe("1");
});

test("the household tablet has the bar outside the areas and no count", async () => {
  const core = fakeCore();
  render(
    <AwayFrame bridge={core.bridge}>
      <QuietProvider bridge={core.bridge} bannerElsewhere>
        <div data-testid="areas">
          <input aria-label="Draft" />
          <Probe />
        </div>
      </QuietProvider>
    </AwayFrame>,
  );
  await core.start();
  const draft = screen.getByLabelText("Draft");
  await core.stop(new Date(2026, 0, 1, 14, 2).getTime());
  await core.keep("list:g");
  const banner = screen.getByText(
    "Home cannot be reached. Showing the copy from 14:02.",
  );
  expect(screen.getAllByRole("status").length).toBeGreaterThan(0);
  expect(screen.getByTestId("areas").contains(banner)).toBe(false);
  expect(screen.getByTestId("count").textContent).toBe("none");
  expect(screen.getByTestId("list").textContent).toBe("marked");
  // The areas were not mounted again.
  expect(screen.getByLabelText("Draft")).toBe(draft);
});

test("a narrow page keeps room for a notice, also beside the banner", async () => {
  // jsdom lays nothing out: each banner is 40 high here.
  Object.defineProperty(HTMLElement.prototype, "offsetHeight", {
    configurable: true,
    get(this: HTMLElement) {
      return this.querySelectorAll('[role="status"], p').length * 40;
    },
  });
  function Page() {
    const { bannerRef, style } = useBannerRoom();
    return (
      <div data-testid="page" style={style}>
        <QuietTop bannerRef={bannerRef} />
      </div>
    );
  }
  try {
    const core = fakeCore();
    render(
      <QuietProvider bridge={core.bridge} notice={<p>A notice</p>}>
        <Page />
      </QuietProvider>,
    );
    const room = () =>
      screen.getByTestId("page").style.getPropertyValue("--quiet-room");
    await core.start();
    expect(room()).toBe("calc(40px + var(--s-2))");
    cleanup();
    render(
      <QuietProvider
        bridge={core.bridge}
        notice={<p>A notice</p>}
        onReachHome={() => {}}
      >
        <Page />
      </QuietProvider>,
    );
    expect(room()).toBe("calc(80px + var(--s-2))");
  } finally {
    Reflect.deleteProperty(HTMLElement.prototype, "offsetHeight");
  }
});

/** Longer than the web admin waits before it says that home is gone. */
const waitForBanner = () => act(() => vi.advanceTimersByTimeAsync(20_100));

test("the web admin says it, shows no panel and comes back with what was typed", async () => {
  vi.useFakeTimers();
  const core = fakeCore();
  const reload = vi.fn();
  render(
    <AdminReach bridge={core.bridge} reload={reload}>
      <input aria-label="Draft" />
    </AdminReach>,
  );
  await core.start();
  fireEvent.input(screen.getByLabelText("Draft"), {
    target: { value: "kept" },
  });
  await core.stop();
  expect(screen.queryByText("Home cannot be reached.")).toBeNull();
  await waitForBanner();
  expect(screen.getByText("Home cannot be reached.")).toBeTruthy();
  expect(screen.getByLabelText("Draft").closest("[hidden]")).not.toBeNull();
  await core.start();
  expect(screen.queryByText("Home cannot be reached.")).toBeNull();
  const draft = screen.getByLabelText("Draft") as HTMLInputElement;
  expect(draft.closest("[hidden]")).toBeNull();
  expect(draft.value).toBe("kept");
  expect(reload).not.toHaveBeenCalled();
  // Signed out elsewhere meanwhile: the page is loaded again, draft or not,
  // and the old panel is not shown.
  await core.stop();
  await core.start(null);
  expect(reload).toHaveBeenCalledTimes(1);
  expect(draft.closest("[hidden]")).not.toBeNull();
});

test("a web admin that is seen again connects at once, and what was asked meanwhile goes out", async () => {
  vi.useFakeTimers();
  const asked = vi.fn(() => ({}));
  const core = fakeCore({ "settings.write": asked });
  const reload = vi.fn();
  render(
    <AdminReach bridge={core.bridge} reload={reload}>
      <input aria-label="Draft" />
    </AdminReach>,
  );
  // Not signed in: the set-up runs like this at first.
  await core.start(null);
  await core.stop();
  const saved = core.bridge.request("settings.write", {} as never);
  expect(asked).not.toHaveBeenCalled();
  fireEvent(document, new Event("visibilitychange"));
  const connects = () =>
    core.sent.filter(([type]) => type === "session.connect").length;
  expect(connects()).toBe(1);
  await core.start(null);
  await saved;
  expect(asked).toHaveBeenCalledTimes(1);
  await waitForBanner();
  expect(screen.queryByText("Home cannot be reached.")).toBeNull();
  expect(reload).not.toHaveBeenCalled();
});

test("a save whose caller may have given up is never sent later", async () => {
  vi.useFakeTimers();
  const asked = vi.fn(() => ({}));
  const core = fakeCore({ "settings.write": asked });
  render(
    <AdminReach bridge={core.bridge}>
      <div />
    </AdminReach>,
  );
  const save = () =>
    core.bridge.request("settings.write", {} as never).then(
      () => "sent",
      () => "failed",
    );
  await core.start();
  await core.stop();
  // Callers give up at the next failed try, or after ten seconds.
  const beforeFailedTry = save();
  await core.stop();
  expect(await beforeFailedTry).toBe("failed");
  const waitedLong = save();
  await act(() => vi.advanceTimersByTimeAsync(5100));
  expect(await waitedLong).toBe("failed");
  await core.start();
  expect(asked).not.toHaveBeenCalled();
});

test("what a start-up asks at the welcome goes out, also after home was given up", async () => {
  vi.useFakeTimers();
  const asked = vi.fn(() => ({}));
  const core = fakeCore({ "health.ping": asked });
  // As the start-up: its effect runs first, and it asks once per welcome.
  function StartUp() {
    useEffect(
      () =>
        onWelcome(core.bridge, () => {
          core.bridge.request("health.ping", {}).catch(() => {});
        }),
      [],
    );
    return null;
  }
  render(
    <AdminReach bridge={core.bridge} panelOpen={false}>
      <StartUp />
    </AdminReach>,
  );
  await core.stop();
  await waitForBanner();
  await core.start();
  expect(asked).toHaveBeenCalledTimes(1);
});

test("a connection that died without a word is replaced when the web admin is seen again", async () => {
  vi.useFakeTimers();
  const core = fakeCore();
  core.bridge.request = () => new Promise(() => {});
  render(
    <AdminReach bridge={core.bridge}>
      <div />
    </AdminReach>,
  );
  await core.start();
  fireEvent(document, new Event("visibilitychange"));
  expect(core.sent).toEqual([]);
  await waitForBanner();
  expect(core.sent).toEqual([
    ["session.connect", { address: window.location.host }],
  ]);
});

test("a web admin page nobody types in is read again when its reads were cut off", async () => {
  const core = fakeCore();
  core.bridge.request = () => new Promise(() => {});
  function Page() {
    return <output data-testid="refreshes">{useRefreshCount()}</output>;
  }
  render(
    <AdminReach bridge={core.bridge}>
      <Page />
    </AdminReach>,
  );
  await core.start();
  await core.stop();
  await core.start();
  // Nothing was cut off: the page stays as it is.
  expect(screen.getByTestId("refreshes").textContent).toBe("0");
  core.bridge.request("people.list", {}).catch(() => {});
  await core.stop();
  await core.start();
  expect(screen.getByTestId("refreshes").textContent).toBe("1");
});

test("a change made during a read is read again after it", async () => {
  const core = fakeCore();
  // The replies are held back, to be given by hand.
  const replies: (() => void)[] = [];
  const request = core.bridge.request;
  core.bridge.request = (type, body) =>
    new Promise((resolve) => {
      replies.push(() => resolve(request(type, body)));
    });
  render(
    <QuietProvider bridge={core.bridge}>
      <Probe />
    </QuietProvider>,
  );
  await core.stop();
  await core.keep("list:g");
  // One read in flight, however much changed meanwhile.
  expect(replies).toHaveLength(1);
  await act(async () => replies[0]?.());
  expect(replies).toHaveLength(2);
  await act(async () => replies[1]?.());
  expect(screen.getByTestId("list").textContent).toBe("marked");
});

test("the wait line shows while the server has not answered", async () => {
  let answer: () => void = () => {};
  const core = fakeCore();
  core.bridge.request = () =>
    new Promise((resolve) => {
      answer = () => resolve({ type: "email", id: 1, body: {} });
    });
  render(
    <QuietProvider bridge={core.bridge}>
      <Probe />
    </QuietProvider>,
  );
  await core.start();
  // The half second is the line's own.
  await act(async () => {
    void core.bridge.request("email.get", { email: "e1" } as never);
  });
  expect(await screen.findByRole("progressbar")).toBeTruthy();
  await act(async () => answer());
  expect(screen.queryByRole("progressbar")).toBeNull();
});

test("Summarise is waited for until its turn answers", async () => {
  let receive: (text: string) => void = () => {};
  const bridge = createBridge({
    post: () => {},
    start: (to) => {
      receive = to;
    },
    close: () => {},
  });
  const say = (type: string, body: object, re?: number) =>
    act(async () => receive(JSON.stringify({ type, id: 9, re, body })));
  render(
    <QuietProvider bridge={bridge}>
      <Probe />
    </QuietProvider>,
  );
  await say("session.welcome", { device: "d1", household_name: "Home" });
  let press = 0;
  await act(async () => {
    press = bridge.send("email.summarise", {} as never);
  });
  await say("email.summary_started", {}, press);
  expect(await screen.findByRole("progressbar")).toBeTruthy();
  await say("voice.text", { line: 1, from: "assistant", append: "It" });
  expect(screen.queryByRole("progressbar")).toBeNull();
});

test("a welcome that came early is known to the web admin", async () => {
  let receive: (text: string) => void = () => {};
  const bridge = createBridge({
    post: () => {},
    start: (to) => {
      receive = to;
    },
    close: () => {},
  });
  const say = (type: string, id: number) =>
    act(async () =>
      receive(
        JSON.stringify({
          type,
          id,
          body: { device: "d1", household_name: "Home" },
        }),
      ),
    );
  await say("session.welcome", 1);
  // As the start-up screens: a child, whose effect runs first.
  function StartUp() {
    useEffect(() => onWelcome(bridge, () => {}), []);
    return null;
  }
  const reload = vi.fn();
  render(
    <AdminReach bridge={bridge} reload={reload}>
      <StartUp />
      <div data-save-bar="" />
    </AdminReach>,
  );
  await say("session.connect_failed", 2);
  await say("session.welcome", 3);
  expect(reload).not.toHaveBeenCalled();
});

test("an unanswered request of the web admin ends with the connection", async () => {
  const core = fakeCore();
  core.bridge.request = () => new Promise(() => {});
  render(
    <AdminReach bridge={core.bridge}>
      <div />
    </AdminReach>,
  );
  await core.start();
  const save = expect(
    core.bridge.request("settings.write", {} as never),
  ).rejects.toThrow("Home cannot be reached.");
  await core.stop();
  await save;
});

test("the web admin's wait line shows until each answer, and never for good", async () => {
  vi.useFakeTimers();
  const answers: (() => void)[] = [];
  const core = fakeCore();
  core.bridge.request = () =>
    new Promise((resolve) => {
      answers.push(() => resolve({ type: "people", id: 1, body: {} }));
    });
  render(
    <AdminReach bridge={core.bridge}>
      <AdminWaitLine bridge={core.bridge} />
    </AdminReach>,
  );
  await core.start();
  const ask = (type: "people.list" | "health.ping") =>
    act(async () => {
      core.bridge.request(type, {}).catch(() => {});
    });
  const line = () => screen.queryByRole("progressbar");
  const pass = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));
  // The panel's own sign of life is nobody's wait.
  await ask("health.ping");
  expect(line()).toBeNull();
  await ask("people.list");
  await ask("people.list");
  expect(line()).not.toBeNull();
  await act(async () => answers[1]?.());
  await pass(200);
  expect(line()).not.toBeNull();
  await act(async () => answers[2]?.());
  await pass(200);
  expect(line()).toBeNull();
  // The connection is lost: nothing is waited for any more.
  await ask("people.list");
  await core.stop();
  await pass(200);
  expect(line()).toBeNull();
  await core.start();
  // An answer that never comes.
  await ask("people.list");
  expect(line()).not.toBeNull();
  await pass(60_200);
  expect(line()).toBeNull();
});

test("requests in a row are one wait, and what nobody waits for is none", async () => {
  vi.useFakeTimers();
  const answers: (() => void)[] = [];
  const core = fakeCore();
  core.bridge.request = () =>
    new Promise((resolve) => {
      answers.push(() => resolve({ type: "people", id: 1, body: {} }));
    });
  render(
    <AdminReach bridge={core.bridge}>
      <AdminWaitLine bridge={core.bridge} />
    </AdminReach>,
  );
  await core.start();
  const list = () => core.bridge.request("people.list", {});
  const line = () => screen.queryByRole("progressbar");
  const pass = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));

  // Two of 0.4 seconds: the same line, so its half second runs on.
  await act(async () => void list().then(list));
  const first = line();
  expect(first).not.toBeNull();
  await pass(400);
  await act(async () => answers[0]?.());
  await pass(400);
  expect(answers).toHaveLength(2);
  expect(line()).toBe(first);
  await act(async () => answers[1]?.());
  await pass(200);
  expect(line()).toBeNull();

  // One of 0.4 seconds: gone before its half second is over.
  await act(async () => void list());
  await pass(400);
  await act(async () => answers[2]?.());
  await pass(100);
  expect(line()).toBeNull();

  // Asked on a timer: no wait, also inside a call with a limit.
  await act(async () => {
    askInBackground(list);
    askInBackground(() => askWithLimit(list));
  });
  expect(line()).toBeNull();

  // The page gives up: the wait is over, though no answer came.
  let giveUp = () => {};
  await act(async () => {
    giveUp = askWithLimit(list).giveUp;
  });
  expect(line()).not.toBeNull();
  await act(async () => giveUp());
  await pass(200);
  expect(line()).toBeNull();
});

test("Try again sends session.retry", async () => {
  const core = fakeCore();
  render(
    <QuietProvider bridge={core.bridge}>
      <Probe />
    </QuietProvider>,
  );
  await core.stop();
  fireEvent.click(screen.getByRole("button", { name: "Try again" }));
  expect(core.sent).toContainEqual(["session.retry", {}]);
});
