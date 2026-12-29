// @vitest-environment jsdom

import { createBridge, type Envelope } from "@heem/bridge";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { App } from "./App";
import type { CoreEvents } from "./bridge";
import { browserPlatform } from "./browserPlatform";
import { LOOK_AGAIN_MS } from "./messages";
import { REMOVAL_WAIT_MS, WITHDRAW_WAIT_MS } from "./session";
import { createTabPlace } from "./tabPlace";
import { START_WAIT_MS } from "./WebApp";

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

type Message = [type: string, body: object];

const registration = {
  waiting_token: "t1",
  device_name: "Kitchen tablet",
  room_name: "Kitchen",
};
const ofAda = { device_id: "d1", person_id: "ada" };
const signedInAs: Message = ["device_copy.identity", ofAda];
const waits: Message = ["device_copy.waiting_registration", { registration }];

/** What the core answers in a browser that is not set up. */
const notSetUp: Record<string, Message> = {
  "device_copy.identity_read": ["device_copy.identity", {}],
  "device_copy.waiting_registration_read": [
    "device_copy.waiting_registration",
    {},
  ],
  "device_copy.waiting_registration_save": waits,
  "device_copy.waiting_registration_forget": [
    "device_copy.waiting_registration",
    {},
  ],
  "device_copy.people_read": [
    "device_copy.people",
    { people: [{ person_id: "ada", name: "Ada", has_photo: false }] },
  ],
};

/** A page on a core with these answers, which can change. */
async function openPage(changed: Record<string, Message> = {}) {
  const answers: Record<string, Message> = { ...notSetUp, ...changed };
  let receive: (text: string) => void = () => {};
  let events: CoreEvents | undefined;
  const sent: Envelope[] = [];
  const loadAnew = vi.fn();
  const clearCopy = vi.fn(async () => {});
  const give = ([type, body]: Message, re?: number) =>
    receive(JSON.stringify({ type, id: 1, body, re }));
  const open = vi.fn(async (given: CoreEvents) => {
    events = given;
    return createBridge({
      start: (listener) => {
        receive = listener;
      },
      post: (text) => {
        const message = JSON.parse(text) as Envelope;
        sent.push(message);
        const answer = answers[message.type];
        if (answer) queueMicrotask(() => give(answer, message.id));
      },
      close: () => {},
    });
  });
  await act(async () => {
    render(
      <App
        // Without Web Locks: the tab has its place at once.
        place={createTabPlace(undefined, "place")}
        core={{ open, clearCopy }}
        platform={{ ...browserPlatform, loadAnew }}
      />,
    );
  });
  return {
    open,
    loadAnew,
    clearCopy,
    answers,
    say: (...message: Message) => act(async () => give(message)),
    /** The same within an `act`, for messages that come right after another. */
    give: (...message: Message) => give(message),
    end: (how: (events: CoreEvents) => void) =>
      act(async () => events && how(events)),
    bodiesOf: (type: string) =>
      sent.filter((one) => one.type === type).map(({ body }) => body),
  };
}

const welcome = (device?: string): Message => [
  "session.welcome",
  {
    version: { major: 1, minor: 0 },
    server_version: "1",
    household_name: "Casa Test",
    device,
  },
];
const title = () => screen.queryByRole("heading")?.textContent;
const press = (name: string) =>
  act(async () => {
    fireEvent.click(screen.getByRole("button", { name }));
  });

test("the set-up shows once home has nothing left to set up itself", async () => {
  const { say, answers } = await openPage();
  expect(title()).toBe("Heem");
  await say("session.connect_failed", {});
  expect(title()).toBe("Home cannot be reached");

  // The answer that says so was lost with its connection.
  await say(...welcome());
  expect(title()).toBe("Home cannot be reached");
  answers["signin.methods_read"] = ["signin.methods", { has_google: false }];
  await say(...welcome());
  expect(title()).toBe("Hello");
  await press("Get started");
  expect(title()).toBe("Whose device is this?");
});

test("before the first set-up of home is finished there is only a message", async () => {
  const { say, loadAnew } = await openPage();
  await say(...welcome());
  await say("setup.needed", { mail_account_set: false });
  expect(title()).toBe("Finish setting up Heem");
  await say("signin.methods", { has_google: false });
  expect(title()).toBe("Finish setting up Heem");
  expect(loadAnew).not.toHaveBeenCalled();
  act(() => {
    document.dispatchEvent(new Event("visibilitychange"));
  });
  expect(loadAnew).toHaveBeenCalledOnce();
});

test("a page in view notices by itself that the first set-up is finished", async () => {
  vi.useFakeTimers();
  try {
    const { say, give, bodiesOf, loadAnew } = await openPage({
      "signin.methods_read": ["signin.methods", { has_google: false }],
    });
    const wait = () => act(() => vi.advanceTimersByTimeAsync(LOOK_AGAIN_MS));
    const needed: Message = ["setup.needed", { mail_account_set: false }];
    await act(async () => {
      give(...welcome());
      give(...needed);
    });
    await wait();
    // The next look waits for the answer to this one.
    await wait();
    expect(bodiesOf("session.connect")).toHaveLength(1);
    // Not finished yet: home says so right after its welcome.
    await act(async () => {
      give(...welcome());
      give(...needed);
    });
    expect(loadAnew).not.toHaveBeenCalled();
    expect(title()).toBe("Finish setting up Heem");
    await wait();
    expect(bodiesOf("session.connect")).toHaveLength(2);
    await say(...welcome());
    expect(loadAnew).toHaveBeenCalledOnce();
  } finally {
    vi.useRealTimers();
  }
});

test("a browser that is set up opens without home, until home removed it", async () => {
  const { say, loadAnew, bodiesOf } = await openPage({
    "device_copy.identity_read": signedInAs,
  });
  expect(screen.getByText("Set up for Ada.")).toBeTruthy();
  expect(bodiesOf("session.page_location")).toEqual([
    { location: "setup_voice_done" },
  ]);
  await say("session.connect_failed", {});
  expect(screen.getByText("Home cannot be reached.")).toBeTruthy();
  await say(...welcome("d1"));
  expect(title()).toBe("Casa Test");
  expect(screen.getByRole("status").textContent).toBe("Connected.");
  expect(loadAnew).not.toHaveBeenCalled();
  await say(...welcome());
  expect(loadAnew).toHaveBeenCalledOnce();
});

test("a device that waits announces itself on each connection", async () => {
  const { say, answers, bodiesOf } = await openPage({
    "device_copy.waiting_registration_read": waits,
  });
  expect(title()).toBe("Waiting for approval");
  await say(...welcome());
  await say("session.connect_failed", {});
  expect(title()).toBe("Waiting for approval");
  // Home lost the request, and gives the new one another token.
  await say(...welcome());
  await say("signin.waiting", { waiting_token: "t2" });
  await say(...welcome());
  const announced = bodiesOf("signin.register");
  expect(announced).toMatchObject(
    ["t1", "t1", "t2"].map((waiting_token) => ({
      kind: "household",
      form: "web_app",
      name: "Kitchen tablet",
      room: "Kitchen",
      waiting_token,
      capabilities: { web_app: true, always_on: true },
    })),
  );
  expect(bodiesOf("device_copy.waiting_registration_save")).toEqual([
    { ...registration, waiting_token: "t2" },
  ]);

  answers["device_copy.identity_read"] = [
    "device_copy.identity",
    { device_id: "d1", household: true },
  ];
  await say("signin.granted", { credential: "c", device: "d1" });
  expect(screen.getByText("Set up as a household device.")).toBeTruthy();
});

test("a device that is not approved forgets that it waits", async () => {
  const { say, bodiesOf, loadAnew } = await openPage({
    "device_copy.waiting_registration_read": waits,
  });
  await say(...welcome());
  await say("signin.refused", { reason: "not_approved" });
  expect(title()).toBe("An admin did not approve this device");
  expect(bodiesOf("device_copy.waiting_registration_forget")).toHaveLength(1);
  // Home ended the connection. It is not announced again.
  await say(...welcome());
  expect(bodiesOf("signin.register")).toHaveLength(1);
  await press("Start over");
  expect(loadAnew).toHaveBeenCalledOnce();
});

test("who stops waiting goes on waiting until home took the request back", async () => {
  vi.useFakeTimers();
  try {
    const { say, bodiesOf, loadAnew } = await openPage({
      "device_copy.waiting_registration_read": waits,
    });
    const startOver = () =>
      screen.queryByRole("button", { name: "Start over" });
    const problem = () => screen.queryByText("Home did not answer. Try again.");
    await say(...welcome());
    // Home may still make a new request, with another token.
    expect(startOver()).toBeNull();
    await say("signin.waiting", { waiting_token: "t1" });
    await press("Start over");
    await press("Start over");
    expect(bodiesOf("signin.withdraw")).toEqual([{ waiting_token: "t1" }]);

    await act(() => vi.advanceTimersByTimeAsync(WITHDRAW_WAIT_MS));
    expect(problem()).not.toBeNull();
    await press("Start over");
    expect(problem()).toBeNull();
    await say("session.connect_failed", {});
    expect(startOver()).toBeNull();
    // It still waits, so it is announced again.
    await say(...welcome());
    expect(bodiesOf("signin.register")).toHaveLength(2);
    expect(problem()).not.toBeNull();
    expect(bodiesOf("device_copy.waiting_registration_forget")).toEqual([]);

    expect(startOver()).toBeNull();
    await say("signin.waiting", { waiting_token: "t1" });
    await press("Start over");
    await say("signin.withdrawn", {});
    expect(bodiesOf("device_copy.waiting_registration_forget")).toHaveLength(1);
    expect(loadAnew).toHaveBeenCalledOnce();
  } finally {
    vi.useRealTimers();
  }
});

test("a new connection forgets an invite that was accepted before asking an admin", async () => {
  const { say, bodiesOf } = await openPage({
    "signin.methods_read": ["signin.methods", { has_google: false }],
    "signin.invite": ["signin.accepted", {}],
    "signin.register": ["signin.waiting", { waiting_token: "t1" }],
  });
  const choose = (name: RegExp) =>
    act(async () => {
      fireEvent.click(screen.getByRole("radio", { name }));
    });
  await say(...welcome());
  await press("Get started");
  await choose(/Household/);
  await press("Continue");
  await choose(/invite code/);
  await press("Continue");
  fireEvent.change(screen.getByLabelText("Invite code"), {
    target: { value: "123456" },
  });
  await press("Continue");
  expect(title()).toBe("Name this device");
  await press("Back");
  await press("Back");
  expect(bodiesOf("session.connect")).toEqual([]);
  await choose(/Ask an admin/);
  await press("Continue");
  expect(bodiesOf("session.connect")).toHaveLength(1);
  fireEvent.change(screen.getByLabelText("Device name"), {
    target: { value: "Kitchen tablet" },
  });
  await press("Continue");
  // It waits for the new connection.
  expect(bodiesOf("signin.register")).toEqual([]);
  await say(...welcome());
  expect(bodiesOf("signin.register")).toHaveLength(1);
  expect(bodiesOf("signin.invite")).toHaveLength(1);
});

test("a page that does not fit the server any more is loaded anew", async () => {
  const { say, loadAnew, bodiesOf } = await openPage({
    "device_copy.identity_read": signedInAs,
  });
  await say(...welcome("d1"));
  await say("session.update_needed", { behind: "app" });
  await say("session.connect_failed", {});
  await press("Try again");
  expect(loadAnew).toHaveBeenCalledOnce();
  expect(bodiesOf("session.connect")).toEqual([]);
});

test("after a removal nothing shows, and the page waits until that is stored", async () => {
  vi.useFakeTimers();
  try {
    const forget = "device_copy.waiting_registration_forget";
    const { say, answers, loadAnew } = await openPage({
      "device_copy.identity_read": signedInAs,
      [forget]: ["device_copy.read_failed", { reason: "full" }],
    });
    await say(...welcome("d1"));
    await say(...welcome());
    expect(screen.queryByText(/Ada|Casa Test/)).toBeNull();
    await act(() => vi.advanceTimersByTimeAsync(REMOVAL_WAIT_MS));
    expect(title()).toBe("Heem could not save this");
    expect(loadAnew).not.toHaveBeenCalled();

    answers[forget] = ["device_copy.waiting_registration", {}];
    await press("Try again");
    expect(loadAnew).toHaveBeenCalledOnce();
  } finally {
    vi.useRealTimers();
  }
});

test("who stops waiting starts over only when that is stored", async () => {
  const { say, answers, loadAnew } = await openPage({
    "signin.register": ["signin.waiting", { waiting_token: "t1" }],
    "signin.withdraw": ["signin.withdrawn", {}],
    "device_copy.waiting_registration_read": waits,
    "device_copy.waiting_registration_forget": [
      "device_copy.read_failed",
      { reason: "full" },
    ],
  });
  await say(...welcome());
  await press("Start over");
  expect(title()).toBe("Heem could not save this");
  expect(loadAnew).not.toHaveBeenCalled();
  answers["device_copy.waiting_registration_forget"] = [
    "device_copy.waiting_registration",
    {},
  ];
  await press("Try again");
  expect(loadAnew).toHaveBeenCalledOnce();
});

test("a household device joins without email, and waits once that is stored", async () => {
  const { say, answers, bodiesOf } = await openPage({
    "signin.methods_read": ["signin.methods", { has_google: false }],
    "signin.register": ["signin.waiting", { waiting_token: "t1" }],
    "device_copy.waiting_registration_save": [
      "device_copy.read_failed",
      { reason: "full" },
    ],
  });
  await say(...welcome());
  await press("Get started");
  expect(screen.queryByText(/Do others use this browser/)).not.toBeNull();
  await act(async () => {
    fireEvent.click(screen.getByRole("radio", { name: /Household/ }));
  });
  expect(screen.queryByText(/Do others use this browser/)).toBeNull();
  await press("Continue");
  expect(title()).toBe("How do you want to join?");
  await press("Continue");
  fireEvent.change(screen.getByLabelText("Device name"), {
    target: { value: "Kitchen tablet" },
  });
  fireEvent.change(screen.getByLabelText("Room"), {
    target: { value: "Kitchen" },
  });
  await press("Continue");
  expect(bodiesOf("rooms.list")).toEqual([]);
  expect(title()).toBe("Heem could not save this");
  answers["device_copy.waiting_registration_save"] = waits;
  await press("Try again");
  expect(title()).toBe("Waiting for approval");
  expect(bodiesOf("device_copy.waiting_registration_save")).toEqual([
    registration,
    registration,
  ]);
});

test("a sign-in that is not stored is stored again, and then the set-up is over", async () => {
  const { say, answers, bodiesOf } = await openPage();
  await say(...welcome());
  await say("signin.not_saved", {});
  expect(title()).toBe("Heem could not save this");
  answers["session.keep_sign_in_again"] = ["signin.not_saved", {}];
  await press("Try again");
  expect(title()).toBe("Heem could not save this");
  expect(bodiesOf("session.page_location")).toEqual([]);

  answers["session.keep_sign_in_again"] = [
    "signin.granted",
    { credential: "c", device: "d1", person: "ada" },
  ];
  answers["device_copy.identity_read"] = signedInAs;
  await press("Try again");
  expect(screen.getByText("Set up for Ada.")).toBeTruthy();
});

test.each([
  ["full", "Heem could not save this"],
  ["no_storage", "Heem could not save this"],
  ["damaged", "Heem cannot open what this browser saved"],
  ["place_taken", "Heem is open in another tab"],
  ["other", "Heem could not start"],
] as const)("a copy that does not open (%s) is told", async (reason, words) => {
  const { end, open, loadAnew } = await openPage();
  await end((events) => events.onOpenFailed({ reason, message: "" }));
  expect(title()).toBe(words);
  if (reason === "place_taken") {
    await press("Use here");
    expect(open).toHaveBeenCalledTimes(2);
  } else {
    await press("Try again");
    expect(loadAnew).toHaveBeenCalledOnce();
  }
});

test("a damaged copy is cleared when the person says so", async () => {
  const { end, clearCopy, loadAnew } = await openPage();
  await end((events) =>
    events.onOpenFailed({ reason: "damaged", message: "" }),
  );
  expect(clearCopy).not.toHaveBeenCalled();
  clearCopy.mockRejectedValueOnce(new Error());
  await press("Reset this app");
  expect(screen.getByRole("alert").textContent).toMatch(/did not clear it/);
  expect(loadAnew).not.toHaveBeenCalled();
  await press("Reset this app");
  expect(loadAnew).toHaveBeenCalledOnce();
});

test("after another person took over, the page begins again", async () => {
  const taken = await openPage();
  await taken.end((events) => events.onStartAgain());
  expect(taken.loadAnew).toHaveBeenCalledOnce();
  cleanup();
  const lost = await openPage();
  await lost.end((events) => events.onStartAgainFailed());
  expect(title()).toBe("Heem could not save this");
});

test("a server that stays silent is told after a while, and may still answer", async () => {
  vi.useFakeTimers();
  try {
    const { say, loadAnew } = await openPage({
      "device_copy.identity_read": signedInAs,
    });
    act(() => vi.advanceTimersByTime(START_WAIT_MS));
    await press("Try again");
    expect(loadAnew).toHaveBeenCalledOnce();
    await say(...welcome("d1"));
    expect(screen.getByRole("status").textContent).toBe("Connected.");
  } finally {
    vi.useRealTimers();
  }
});

test("a tab whose saved copy was taken stops, until Use here", async () => {
  const { say, open } = await openPage({
    "device_copy.identity_read": signedInAs,
  });
  await say("device_copy.save_failed", { reason: "place_taken" });
  expect(title()).toBe("Heem is open in another tab");
  await press("Use here");
  expect(open).toHaveBeenCalledTimes(2);
  expect(screen.getByText("Set up for Ada.")).toBeTruthy();
});
