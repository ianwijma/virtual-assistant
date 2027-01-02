// @vitest-environment jsdom

import { createBridge, type Envelope } from "@heem/bridge";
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
import { App } from "./App";
import type { CoreEvents } from "./bridge";
import { browserPlatform } from "./browserPlatform";
import { fakeLocks } from "./fakeLocks";
import type { KeptPageState } from "./keptPage/keptPage";
import { LOOK_AGAIN_MS } from "./messages";
import { noteReset } from "./reset/clearBrowser";
import { REMOVAL_WAIT_MS, WITHDRAW_WAIT_MS } from "./session";
import { createTabPlace } from "./tabPlace";
import { START_WAIT_MS } from "./WebApp";

/** The microphone and speaker of the browser, which jsdom has none of. */
const devices = vi.hoisted(() => ({
  openMicrophones: 0,
  /** How many were opened, also those that are closed again. */
  openedMicrophones: 0,
  /** What the microphone hears goes to the core. */
  isHeard: false,
  isAllowed: false,
  isRefused: false,
  hasCertificate: true,
}));
vi.mock("./sound/soundDevices", async (original) => {
  const real = await original<typeof import("./sound/soundDevices")>();
  const browserSoundDevices: typeof real.browserSoundDevices = {
    mayOpenMicrophone: () => devices.hasCertificate,
    isMicrophoneAllowed: async () => devices.isAllowed,
    async openMicrophone() {
      if (!devices.hasCertificate) {
        throw new real.MicrophoneError("no_certificate");
      }
      if (devices.isRefused) throw new real.MicrophoneError("refused");
      devices.openMicrophones++;
      devices.openedMicrophones++;
      return {
        stream: {} as MediaStream,
        close: () => void devices.openMicrophones--,
      };
    },
    openOutput: () => ({
      ready: Promise.resolve(),
      openCorePort: () => ({}) as MessagePort,
      closeCorePort() {},
      resume() {},
      isPlaying: () => true,
      hear(heard) {
        devices.isHeard = heard !== undefined;
      },
      close() {},
    }),
  };
  return { ...real, browserSoundDevices };
});

/** The speaker that rings. jsdom has none, unless a test says otherwise. */
const alarm = vi.hoisted(() => ({ canPlay: false, isOn: false }));
vi.mock("./sound/ringSpeaker", () => ({
  openRingSpeaker() {
    if (!alarm.canPlay) throw new Error("no audio context");
    let clock = 0;
    return {
      load: async () => {},
      isRunning: () => true,
      isInterrupted: () => false,
      time: () => clock++,
      resume() {},
      pause() {},
      startAlarm() {
        alarm.isOn = true;
      },
      stopAlarm() {
        alarm.isOn = false;
      },
      close() {},
    };
  },
}));

afterEach(() => {
  alarm.canPlay = false;
  // Before the count: it closes a microphone that is still open.
  cleanup();
  devices.openMicrophones = 0;
  devices.openedMicrophones = 0;
  devices.isHeard = false;
  devices.isAllowed = false;
  devices.isRefused = false;
  devices.hasCertificate = true;
  localStorage.clear();
  sessionStorage.clear();
  history.replaceState(null, "", "/app/");
});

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

const registration = { waiting_token: "t1" };
/** What home says to the device that asks to join, and once it is approved. */
const asked: Message = [
  "signin.waiting",
  { ...registration, match_number: 47 },
];
const approved: Message = ["signin.approved", registration];
const ofAda = { device_id: "d1", person_id: "ada" };
const signedInAs: Message = ["device_copy.identity", ofAda];
const ofHousehold: Message = [
  "device_copy.identity",
  { device_id: "d1", household: true },
];
const waits: Message = ["device_copy.waiting_registration", { registration }];

/** What home knows of Ada's voice, with one sentence and one wake word. */
const voice = (recorded_since?: number): Message => {
  const kept = { recordings_kept: 0, to_record: true };
  const wakeWord = {
    kind: "wake_word",
    phrase: "Hey Juno",
    assistant: "juno",
    assistant_name: "Juno",
  };
  const parts = [
    {
      part: { kind: "sentence", index: 1, text: "Glue the sheet." },
      recordings_needed: 1,
      ...kept,
    },
    { part: wakeWord, recordings_needed: 5, ...kept },
  ];
  return ["device_copy.enrolment", { state: { recorded_since, parts } }];
};
const granted: Message = [
  "signin.granted",
  { credential: "c", device: "d1", person: "ada" },
];
const noCards: Message = [
  "device_copy.closed_cards",
  { card_names: [], wake_word_phrases: [] },
];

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
  "device_copy.settings_read": [
    "device_copy.settings",
    { settings: [], waiting_changes: [] },
  ],
};

/**
 * A page on a core with these answers, which can change. `early`: what the core
 * says before its first answer.
 */
async function openPage(
  changed: Record<string, Message> = {},
  clearCopy = vi.fn(async () => {}),
  early?: Message,
  // Without Web Locks: the tab has its place at once.
  place = createTabPlace(undefined, "place"),
) {
  const answers: Record<string, Message> = { ...notSetUp, ...changed };
  let receive: (text: string) => void = () => {};
  let events: CoreEvents | undefined;
  const sent: Envelope[] = [];
  const loadAnew = vi.fn();
  let kept: KeptPageState = { isWhole: false };
  const keptListeners = new Set<() => void>();
  const keptPage = {
    ...browserPlatform.keptPage,
    keep: vi.fn(),
    get: () => kept,
    subscribe: (listener: () => void) => {
      keptListeners.add(listener);
      return () => void keptListeners.delete(listener);
    },
    lookForNewer: vi.fn(async () => {}),
    loadNewest: vi.fn(async () => {}),
    forget: vi.fn(async () => {}),
  };
  const give = ([type, body]: Message, re?: number) =>
    receive(JSON.stringify({ type, id: 1, body, re }));
  const open = vi.fn(async (given: CoreEvents) => {
    events = given;
    const bridge = createBridge({
      start: (listener) => {
        receive = listener;
      },
      post: (text) => {
        const message = JSON.parse(text) as Envelope;
        if (early && sent.length === 0) queueMicrotask(() => give(early));
        sent.push(message);
        const answer = answers[message.type];
        if (answer) queueMicrotask(() => give(answer, message.id));
      },
      close: () => {},
    });
    const sound = {
      join() {},
      leave() {},
      listen() {},
      microphoneQuiet() {},
      startTake() {},
      endRecording() {},
      onRecorded: () => () => {},
    };
    return { ...bridge, sound };
  });
  await act(async () => {
    render(
      <App
        place={place}
        core={{ open, clearCopy, prepareClearing: () => {} }}
        platform={{ ...browserPlatform, loadAnew, keptPage }}
      />,
    );
  });
  return {
    open,
    loadAnew,
    keptPage,
    clearCopy,
    answers,
    /** What the service worker keeps of the page is this now. */
    keep: (next: KeptPageState) =>
      act(async () => {
        kept = next;
        for (const listener of keptListeners) listener();
      }),
    say: (...message: Message) => act(async () => give(message)),
    /** The same within an `act`, for messages that come right after another. */
    give: (...message: Message) => give(message),
    end: (how: (events: CoreEvents) => void) =>
      act(async () => events && how(events)),
    bodiesOf: (type: string) =>
      sent.filter((one) => one.type === type).map(({ body }) => body),
  };
}

/** Without a person the device is one of the household. */
const welcome = (device?: string, person?: string): Message => [
  "session.welcome",
  {
    version: { major: 1, minor: 0 },
    server_version: "1",
    household_name: "Casa Test",
    device,
    person,
  },
];
const title = () => screen.queryByRole("heading")?.textContent;
/** The step for the voice, whose title is no heading. */
const isAtVoiceStep = () =>
  screen.queryByText("Teach Juno your voice") !== null;
const skipVoiceStep = () =>
  act(async () => {
    fireEvent.click(screen.getByText("Not now"));
  });
const button = (name: string | RegExp) =>
  screen.queryByRole("button", { name });
/** The frame of the app shows, with its areas. */
const isInApp = () => button("Overview") !== null;
/** The idle screen of a household browser shows, and no area. */
const isIdle = () => button("Show the areas") !== null && !isInApp();
const press = (name: string) =>
  act(async () => {
    fireEvent.click(screen.getByRole("button", { name }));
  });
const openHouseholdSettings = async () => {
  await press("Show the areas");
  await press("Settings");
};

test("the set-up shows once home has nothing left to set up itself", async () => {
  const { say, answers, keptPage } = await openPage();
  expect(title()).toBe("Heem");
  await say("session.connect_failed", {});
  expect(title()).toBe("Home cannot be reached");

  // The answer that says so was lost with its connection.
  await say(...welcome());
  expect(title()).toBe("Home cannot be reached");
  expect(keptPage.keep).not.toHaveBeenCalled();
  answers["signin.methods_read"] = ["signin.methods", { has_google: false }];
  await say(...welcome());
  expect(title()).toBe("Hello");
  expect(keptPage.keep).toHaveBeenCalled();
  await press("Get started");
  expect(title()).toBe("Whose device is this?");
});

test("before the first set-up of home is finished there is only a message", async () => {
  const { say, loadAnew, keptPage } = await openPage();
  await say(...welcome());
  expect(keptPage.forget).not.toHaveBeenCalled();
  await say("setup.needed", { mail_account_set: false });
  expect(title()).toBe("Finish setting up Heem");
  // The next page has to come from home, which sends it on.
  expect(keptPage.forget).toHaveBeenCalled();
  expect(keptPage.keep).not.toHaveBeenCalled();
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
  expect(isInApp()).toBe(true);
  expect(bodiesOf("session.page_location")).toEqual([{ location: "main" }]);
  await say("session.connect_failed", {});
  await press("Try again");
  expect(bodiesOf("session.retry")).toHaveLength(1);
  await say(...welcome("d1", "ada"));
  expect(button("Try again")).toBeNull();
  expect(isInApp()).toBe(true);
  expect(loadAnew).not.toHaveBeenCalled();
  await say(...welcome());
  expect(loadAnew).toHaveBeenCalledOnce();
});

test("a personal browser is the app, with calls and without what it cannot do", async () => {
  const { say, bodiesOf } = await openPage({
    "device_copy.identity_read": signedInAs,
    "device_copy.settings_read": [
      "device_copy.settings",
      {
        settings: [
          {
            owner: { type: "device", device: "d1" },
            setting_key: "opening_screen",
            value: "chat",
            version: 1,
          },
        ],
        waiting_changes: [],
      },
    ],
  });
  await say(...welcome("d1", "ada"));
  await say("assistants.assigned", {
    assistants: [{ assistant: "juno", name: "Juno", wake_phrases: [] }],
  });
  // It opens on Chat, as the person chose.
  expect(button("Start a conversation")).toBeTruthy();
  fireEvent.change(screen.getByRole("textbox", { name: "Message Juno" }), {
    target: { value: "Hello" },
  });
  await press("Send");
  expect(bodiesOf("voice.typed")).toMatchObject([
    { assistant: "juno", text: "Hello" },
  ]);
  await press("Assistant");
  expect(button("Talk to Juno")).toBeTruthy();
  await press("Overview");
  expect(button(/^Talk to Juno/)).toBeTruthy();
  // The wake word is not switched on.
  expect(screen.getByText("Tap to talk")).toBeTruthy();
  expect(screen.queryByText(/say “Hey/)).toBeNull();
  expect(button("Clipboard")).toBeNull();
  expect(bodiesOf("call.start")).toEqual([]);

  await press("Settings");
  const groups = screen.getByRole("navigation", { name: "Settings groups" });
  const names = [...groups.querySelectorAll("button")].map(
    (one) => one.textContent,
  );
  // The button of the search field has no words.
  expect(names.filter(Boolean)).toEqual([
    "Back",
    "Look",
    "Voice",
    "About you",
    "Feedback",
    "About",
    "Dangerous actions",
  ]);
  await press("Look");
  expect(screen.getByText("Opens on")).toBeTruthy();
  expect(screen.queryByText("See-through launcher")).toBeNull();
  await act(async () => {
    fireEvent.click(screen.getByRole("button", { name: /^Accent/ }));
  });
  expect(screen.getByText("This web app")).toBeTruthy();
});

test("the card in the assistant's area opens the page Your voice, and stays closed", async () => {
  const closed: Message = [
    "device_copy.closed_cards",
    { card_names: ["voice_enrolment"], wake_word_phrases: [] },
  ];
  const openAssistant = async (cards: Message) => {
    const page = await openPage({
      "device_copy.identity_read": signedInAs,
      "device_copy.enrolment_read": voice(),
      "device_copy.closed_cards_read": cards,
      "device_copy.card_close": closed,
    });
    await page.say(...welcome("d1", "ada"));
    await press("Assistant");
    return page;
  };
  const page = await openAssistant(noCards);
  await press("Record");
  expect(window.location.pathname).toBe("/app/settings/voice");
  expect(button("Start")).toBeTruthy();
  await press("Start");
  expect(screen.getByText("Glue the sheet.")).toBeTruthy();
  expect(devices.openMicrophones).toBe(1);

  await press("Put away");
  expect(page.bodiesOf("device_copy.card_close")).toEqual([
    { card_name: "voice_enrolment" },
  ]);
  expect(button("Record")).toBeNull();
  cleanup();

  // Loaded anew, the saved copy says that it is closed.
  history.replaceState(null, "", "/app/");
  const again = await openAssistant(closed);
  expect(again.bodiesOf("device_copy.closed_cards_read")).not.toEqual([]);
  expect(button("Record")).toBeNull();
});

test("the set-up of a person ends with their voice, and then the app opens", async () => {
  const { say, bodiesOf } = await openPage({
    "signin.methods_read": ["signin.methods", { has_google: false }],
    "device_copy.enrolment_read": voice(),
  });
  await say(...welcome());
  expect(title()).toBe("Hello");
  await say(...granted);
  expect(isAtVoiceStep()).toBe(true);
  // A new page comes back to it until it is over.
  const locations = () => bodiesOf("session.page_location");
  expect(locations()).toEqual([{ location: "setup_voice" }]);

  await press("Start");
  // It first reads what there is to record.
  expect(await screen.findByText("Glue the sheet.")).toBeTruthy();
  await waitFor(() => expect(devices.openMicrophones).toBe(1));
  const see = (state: DocumentVisibilityState) =>
    act(async () => {
      vi.spyOn(document, "visibilityState", "get").mockReturnValue(state);
      document.dispatchEvent(new Event("visibilitychange"));
    });
  try {
    await see("hidden");
    await see("visible");
  } finally {
    vi.restoreAllMocks();
  }
  expect(screen.getByText("Paused")).toBeTruthy();
  expect(devices.openMicrophones).toBe(0);
  await press("Continue");
  expect(devices.openMicrophones).toBe(1);

  await press("Pause");
  await press("Stop");
  // The one on the sheet, which is over the other.
  const stops = screen.getAllByRole("button", { name: "Stop" });
  await act(async () => {
    fireEvent.click(stops[stops.length - 1]);
  });
  expect(isAtVoiceStep()).toBe(true);
  expect(devices.openMicrophones).toBe(0);
  await skipVoiceStep();
  expect(isInApp()).toBe(true);
  expect(locations()).toEqual([
    { location: "setup_voice" },
    { location: "setup_voice_done" },
    { location: "main" },
  ]);
});

test("a refused microphone does not hold the set-up up", async () => {
  devices.isRefused = true;
  const { say, bodiesOf } = await openPage({
    "signin.methods_read": ["signin.methods", { has_google: false }],
    "device_copy.enrolment_read": voice(),
  });
  await say(...welcome());
  await say(...granted);
  await press("Start");
  expect(await screen.findByText("Allow the microphone")).toBeTruthy();
  expect(button("Try again")).toBeTruthy();
  await skipVoiceStep();
  expect(isInApp()).toBe(true);
  expect(bodiesOf("session.page_location")).toContainEqual({
    location: "setup_voice_done",
  });
});

test("the set-up has no step for a voice that home has already", async () => {
  const { say } = await openPage({
    "signin.methods_read": ["signin.methods", { has_google: false }],
    "device_copy.enrolment_read": voice(1),
  });
  await say(...welcome());
  await say(...granted);
  expect(isInApp()).toBe(true);
});

test("a new page comes back to the step, which says that the certificate is missing", async () => {
  devices.hasCertificate = false;
  const { say, bodiesOf, loadAnew } = await openPage(
    {
      "device_copy.identity_read": signedInAs,
      "device_copy.enrolment_read": voice(),
    },
    undefined,
    ["session.page_location", { location: "setup_voice" }],
  );
  expect(isInApp()).toBe(false);
  await say(...welcome("d1", "ada"));
  expect(screen.getByText("This device needs a certificate")).toBeTruthy();
  expect(screen.getByText("Not now")).toBeTruthy();
  expect(button("Show how")).toBeTruthy();
  expect(button("Start")).toBeNull();
  // Home removed the device meanwhile: that goes before the step.
  await say(...welcome());
  expect(bodiesOf("device_copy.waiting_registration_forget")).toHaveLength(1);
  expect(loadAnew).toHaveBeenCalledOnce();
});

const listening = (while_page_in_view: boolean): Message => [
  "device_copy.web_app_listening",
  { while_page_in_view },
];
const notHeard = () =>
  screen.queryAllByText("Heem does not hear the wake word yet.");

test("a page that was loaded anew says that it needs a touch, and any touch will do", async () => {
  const { say } = await openPage({
    "device_copy.identity_read": signedInAs,
    "device_copy.web_app_listening_read": listening(true),
  });
  // Home comes first.
  expect(notHeard()).toEqual([]);
  await say(...welcome("d1", "ada"));
  await say("assistants.assigned", {
    assistants: [{ assistant: "juno", name: "Juno", wake_phrases: [] }],
  });
  expect(notHeard()).toHaveLength(1);
  expect(button("Start listening")).toBeTruthy();
  expect(devices.openMicrophones).toBe(0);
  expect(screen.getByText("Tap to talk")).toBeTruthy();

  // The touch also does what it was meant for.
  await press("Assistant");
  expect(notHeard()).toEqual([]);
  expect(devices.openMicrophones).toBe(1);
  expect(screen.getByText("Tap or say “Hey Juno”")).toBeTruthy();

  // As on the phone: the conversation shows End here, and is folded elsewhere.
  await say("voice.text", {
    line: 1,
    from: "heard",
    append: "Hey Juno",
    done: true,
    assistant: "juno",
  });
  expect(button("End")).toBeTruthy();
  await press("Timeline");
  await press("Mute");
  expect(button("Muted")).toBeTruthy();
  await press("End");
  expect(button("End")).toBeNull();
  await say("voice.closed", {});
  expect(devices.openMicrophones).toBe(1);
  await say("session.connect_failed", {});
  expect(devices.openMicrophones).toBe(0);
});

test("the touch that switches the wake word off opens no microphone", async () => {
  history.replaceState(null, "", "/app/settings/voice/listening");
  const { say } = await openPage({
    "device_copy.identity_read": signedInAs,
    "device_copy.web_app_listening_read": listening(true),
  });
  await say(...welcome("d1", "ada"));
  expect(notHeard()).not.toEqual([]);
  await act(async () => {
    fireEvent.click(
      screen.getByRole("switch", { name: "While Heem is open and in view" }),
    );
  });
  expect(notHeard()).toEqual([]);
  expect(devices.openedMicrophones).toBe(0);
});

test("the strip says Muted exactly while home does not hear the person", async () => {
  devices.isAllowed = true;
  const { say, answers, bodiesOf } = await openPage({
    "device_copy.identity_read": signedInAs,
    "device_copy.web_app_listening_read": listening(true),
    "call.start": ["permission.denied", { action: "call.start" }],
  });
  const connect = async () => {
    await say(...welcome("d1", "ada"));
    await say("assistants.assigned", {
      assistants: [{ assistant: "juno", name: "Juno", wake_phrases: [] }],
    });
  };
  /** The wake word started a conversation, which is folded on this page. */
  const speak = () =>
    say("voice.text", {
      line: 1,
      from: "heard",
      append: "Hey Juno",
      done: true,
      assistant: "juno",
    });
  const isHeard = () => {
    // One of the two always shows, and says the same as the microphone does.
    expect(button("Mute") !== null).toBe(devices.isHeard);
    expect(button("Muted") !== null).toBe(!devices.isHeard);
    return devices.isHeard;
  };
  await connect();
  await press("Timeline");
  await speak();
  expect(isHeard()).toBe(true);

  // The connection drops and returns, or only the return is heard of.
  for (const isDropTold of [true, false]) {
    await press("Mute");
    expect(isHeard()).toBe(false);
    if (isDropTold) await say("session.connect_failed", {});
    await connect();
    await speak();
    expect(isHeard()).toBe(true);
  }

  // A call that home refuses.
  await press("Mute");
  await press("Assistant");
  await press("Talk to Juno");
  expect(bodiesOf("call.mute").at(-1)).toEqual({ muted: false });
  await press("Timeline");
  expect(isHeard()).toBe(true);

  // The switch off ends the conversation, as End does.
  await press("Mute");
  await press("Settings");
  await press("Voice");
  await press("Listening");
  const inView = screen.getByRole("switch", {
    name: "While Heem is open and in view",
  });
  answers["call.end"] = ["voice.closed", {}];
  for (const isOn of [false, true]) {
    answers["device_copy.web_app_listening_choose"] = listening(isOn);
    await act(async () => {
      fireEvent.click(inView);
    });
    expect(devices.openMicrophones).toBe(isOn ? 1 : 0);
    expect(devices.isHeard).toBe(isOn);
    expect(button("Mute") ?? button("Muted")).toBeNull();
    // Only the one conversation: switching it on ends nothing.
    expect(bodiesOf("call.end")).toHaveLength(1);
  }
  await speak();
  expect(isHeard()).toBe(true);
});

test("the page Listening has its own address, and its switches act at once", async () => {
  history.replaceState(null, "", "/app/settings/voice/listening");
  const { say, answers, bodiesOf } = await openPage({
    "device_copy.identity_read": signedInAs,
    "device_copy.enrolment_read": voice(1),
    "device_copy.web_app_listening_read": listening(false),
    "device_copy.web_app_listening_choose": listening(true),
    "device_copy.settings_save": [
      "device_copy.settings_saved",
      {
        results: [
          {
            owner: { type: "device", device: "d1" },
            setting_key: "conversation_mode",
            outcome: { type: "applied", version: 1 },
          },
        ],
      },
    ],
  });
  await say(...welcome("d1", "ada"));
  expect(window.location.pathname).toBe("/app/settings/voice/listening");
  const inView = () =>
    screen.getByRole("switch", { name: "While Heem is open and in view" });
  const isOn = (one: HTMLElement) => one.getAttribute("aria-checked");
  expect(isOn(inView())).toBe("false");
  await act(async () => {
    fireEvent.click(inView());
  });
  expect(isOn(inView())).toBe("true");
  expect(devices.openMicrophones).toBe(1);
  expect(bodiesOf("device_copy.web_app_listening_choose")).toEqual([
    { while_page_in_view: true },
  ]);

  const listensOn = screen.getByRole("switch", {
    name: "Listen on without the wake word",
  });
  await act(async () => {
    fireEvent.click(listensOn);
  });
  expect(isOn(listensOn)).toBe("true");
  expect(bodiesOf("device_copy.settings_save")).toMatchObject([
    {
      changes: [
        {
          owner: { type: "device", device: "d1" },
          setting_key: "conversation_mode",
          value: "continuous",
        },
      ],
    },
  ]);

  // Not kept: it says so, and the person is not heard all the same.
  answers["device_copy.web_app_listening_choose"] = [
    "device_copy.read_failed",
    { reason: "full" },
  ];
  await act(async () => {
    fireEvent.click(inView());
  });
  expect(isOn(inView())).toBe("false");
  expect(devices.openMicrophones).toBe(0);
  expect(screen.getByText(/Your changes were not saved/)).toBeTruthy();
});

test("the page Listening says what is missing: a recorded voice, and the certificate", async () => {
  devices.hasCertificate = false;
  history.replaceState(null, "", "/app/settings/voice/listening");
  const { say } = await openPage({
    "device_copy.identity_read": signedInAs,
    "device_copy.enrolment_read": voice(),
    "device_copy.web_app_listening_read": listening(false),
    "device_copy.web_app_listening_choose": listening(true),
  });
  await say(...welcome("d1", "ada"));
  const listensOn = screen.getByRole("switch", {
    name: "Listen on without the wake word",
  });
  expect((listensOn as HTMLButtonElement).disabled).toBe(true);
  await act(async () => {
    fireEvent.click(
      screen.getByRole("switch", { name: "While Heem is open and in view" }),
    );
  });
  expect(
    screen.getAllByText(/needs the certificate of your home/).length,
  ).toBeGreaterThan(0);
  await press("Record your voice");
  expect(window.location.pathname).toBe("/app/settings/voice");
});

/** A personal browser with its assistant, a call to it started by a touch. */
async function startCall() {
  const page = await openPage({ "device_copy.identity_read": signedInAs });
  await page.say(...welcome("d1", "ada"));
  await page.say("assistants.assigned", {
    assistants: [{ assistant: "juno", name: "Juno", wake_phrases: [] }],
  });
  await press("Assistant");
  await press("Talk to Juno");
  return page;
}

test("a call opens the microphone at the touch, and End closes it", async () => {
  const { bodiesOf } = await startCall();
  expect(bodiesOf("call.start")).toEqual([{ assistant: "juno" }]);
  expect(devices.openMicrophones).toBe(1);
  await press("End");
  expect(bodiesOf("call.end")).toHaveLength(1);
  expect(devices.openMicrophones).toBe(0);
});

const lost = () =>
  screen.queryByText("The call ended because the connection was lost.");

test("a call that is lost with its connection is told once home is back, and called again", async () => {
  const { say, bodiesOf } = await startCall();
  await say("session.connect_failed", {});
  expect(devices.openMicrophones).toBe(0);
  expect(lost()).toBeNull();
  await say(...welcome("d1", "ada"));
  expect(lost()).toBeTruthy();
  await press("Call again");
  expect(bodiesOf("call.start")).toEqual([
    { assistant: "juno" },
    { assistant: "juno" },
  ]);
  expect(devices.openMicrophones).toBe(1);
  expect(lost()).toBeNull();
});

test("a lost call can be tried again when home refuses the next one", async () => {
  const { say, answers, bodiesOf } = await startCall();
  await say("session.connect_failed", {});
  await say(...welcome("d1", "ada"));
  answers["call.start"] = ["permission.denied", { action: "call.start" }];
  await press("Call again");
  expect(bodiesOf("call.start")).toHaveLength(2);
  expect(devices.openMicrophones).toBe(0);
  expect(lost()).toBeTruthy();
});

test("a call that was ended is not told as lost", async () => {
  const { say } = await startCall();
  await press("End");
  await say("session.connect_failed", {});
  await say(...welcome("d1", "ada"));
  expect(lost()).toBeNull();
});

test("a refused microphone is told on every screen of the call, and typing stays", async () => {
  devices.isRefused = true;
  const widthBefore = window.innerWidth;
  const bar = () => screen.queryAllByText(/^Heem may not use the microphone/);
  try {
    for (const width of [widthBefore, 390]) {
      window.innerWidth = width;
      await startCall();
      expect(bar()).toHaveLength(1);
      expect(screen.getByText("No microphone")).toBeTruthy();
      expect(screen.queryByText("Listening")).toBeNull();
      // Narrow, the chat is a page of its own with the call folded on it.
      // The call's own button: narrow, the tab bar has one of this name too.
      const [chat] = screen.getAllByRole("button", { name: "Chat" });
      await act(async () => {
        if (chat) fireEvent.click(chat);
      });
      expect(bar()).toHaveLength(1);
      expect(
        screen.getByRole("textbox", { name: "Message Juno" }),
      ).toBeTruthy();
      expect(screen.queryByText(/Say something/)).toBeNull();
      await press("End");
      expect(bar()).toEqual([]);
      cleanup();
    }
  } finally {
    window.innerWidth = widthBefore;
  }
});

test("what home says before the kept sign-in is read is heard by all", async () => {
  vi.useFakeTimers();
  try {
    await openPage(
      { "device_copy.identity_read": signedInAs },
      undefined,
      welcome("d1", "ada"),
    );
    // Neither the page nor the frame waits for a welcome any more.
    await act(() => vi.advanceTimersByTimeAsync(START_WAIT_MS));
    expect(button("Try again")).toBeNull();
    await press("Chat");
    expect(screen.getByRole("textbox", { name: /^Message/ })).toBeTruthy();
  } finally {
    vi.useRealTimers();
  }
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
  await say("signin.waiting", { waiting_token: "t2", match_number: 63 });
  expect(screen.getByText("63")).toBeTruthy();
  await say(...welcome());
  // The number stays, also while home has not answered yet.
  expect(screen.getByText("63")).toBeTruthy();
  const announced = bodiesOf("signin.ask_to_join");
  expect(announced).toMatchObject(
    ["t1", "t1", "t2"].map((waiting_token) => ({
      form: "web_app",
      waiting_token,
      capabilities: { web_app: true, always_on: true },
    })),
  );
  expect(bodiesOf("device_copy.waiting_registration_save")).toEqual([
    { waiting_token: "t2" },
  ]);

  answers["device_copy.identity_read"] = ofHousehold;
  await say("signin.granted", { credential: "c", device: "d1" });
  expect(isIdle()).toBe(true);
});

test("a device that was approved while it was away goes on with its name, and keeps what is typed", async () => {
  const { say, answers, bodiesOf } = await openPage({
    "device_copy.waiting_registration_read": waits,
    "signin.ask_to_join": approved,
    "signin.devices_list": ["signin.devices", { devices: [] }],
    "rooms.list": [
      "rooms.listed",
      { rooms: [{ room: "1", room_name: "Kitchen" }] },
    ],
  });
  expect(title()).toBe("Waiting for approval");
  await say(...welcome());
  expect(title()).toBe("Name this device");
  const name = screen.getByLabelText("Device name");
  fireEvent.change(name, { target: { value: "Kitchen tablet" } });
  fireEvent.click(screen.getByRole("option", { name: /Create new device/ }));
  fireEvent.change(screen.getByLabelText("Room"), {
    target: { value: "kitchen" },
  });

  await say("session.connect_failed", {});
  expect(button("Start over")).toBeNull();
  await say(...welcome());
  expect(bodiesOf("signin.ask_to_join")).toHaveLength(2);
  expect(name.isConnected).toBe(true);
  expect(button("Start over")).not.toBeNull();

  answers["signin.register"] = [
    "signin.granted",
    { credential: "c", device: "d1" },
  ];
  answers["device_copy.identity_read"] = ofHousehold;
  await press("Continue");
  expect(bodiesOf("signin.register")).toMatchObject([
    {
      kind: "household",
      form: "web_app",
      name: "Kitchen tablet",
      room: "Kitchen",
      waiting_token: "t1",
    },
  ]);
  expect(isIdle()).toBe(true);
});

test("a household browser that is loaded anew shows the idle screen, and never what is a person's", async () => {
  vi.useFakeTimers();
  // An address that a person's page would open.
  history.replaceState(null, "", "/app/settings/look");
  let hasShownPersonal = false;
  const watch = new MutationObserver(() => {
    if (isInApp() || button("Look")) hasShownPersonal = true;
  });
  watch.observe(document.body, { childList: true, subtree: true });
  try {
    const { say, loadAnew } = await openPage({
      "device_copy.identity_read": ofHousehold,
    });
    expect(isIdle()).toBe(true);
    expect(window.location.pathname).toBe("/app/");
    // Without home too.
    await say("session.connect_failed", {});
    expect(isIdle()).toBe(true);
    expect(button("Try again")).toBeTruthy();
    await say(...welcome("d1"));
    expect(isIdle()).toBe(true);
    expect(hasShownPersonal).toBe(false);

    // A touch opens the areas, which go by themselves.
    watch.disconnect();
    await openHouseholdSettings();
    expect(screen.getByText("Chat text size")).toBeTruthy();
    expect(screen.queryByText("Volume")).toBeNull();
    expect(screen.queryByText("Brightness")).toBeNull();
    await act(() => vi.advanceTimersByTimeAsync(60_000));
    expect(isIdle()).toBe(true);

    watch.observe(document.body, { childList: true, subtree: true });
    await say(...welcome());
    expect(loadAnew).toHaveBeenCalledOnce();
    expect(hasShownPersonal).toBe(false);
  } finally {
    watch.disconnect();
    vi.useRealTimers();
  }
});

/** A household browser that home knows, with what its copy says of listening. */
async function openHousehold(listeningRead: Message) {
  const page = await openPage({
    "device_copy.identity_read": ofHousehold,
    "device_copy.web_app_listening_read": listeningRead,
  });
  await page.say(...welcome("d1"));
  return page;
}
const mayTurnOff = () =>
  screen.queryAllByText(/^This screen may turn off by itself/);

test("a household browser listens by itself after the set-up", async () => {
  devices.isAllowed = true;
  const { say, answers } = await openPage({
    "device_copy.waiting_registration_read": waits,
    "device_copy.web_app_listening_read": listening(true),
  });
  await say(...welcome());
  expect(devices.openMicrophones).toBe(0);
  answers["device_copy.identity_read"] = ofHousehold;
  await say("signin.granted", { credential: "c", device: "d1" });
  expect(isIdle()).toBe(true);
  expect(devices.isHeard).toBe(true);
  expect(notHeard()).toEqual([]);
});

test("the idle screen says in one bar what is wrong: the wake word first, then the screen", async () => {
  // jsdom keeps no screen on.
  const { say } = await openHousehold(listening(true));
  expect(notHeard()).toHaveLength(1);
  expect(mayTurnOff()).toEqual([]);
  // Home comes first.
  await say("session.connect_failed", {});
  expect(notHeard()).toEqual([]);
  expect(button("Try again")).toBeTruthy();
  await say(...welcome("d1"));

  await press("Start listening");
  expect(isIdle()).toBe(true);
  expect(devices.isHeard).toBe(true);
  expect(notHeard()).toEqual([]);

  expect(mayTurnOff()).toHaveLength(1);
  await press("Show the areas");
  expect(mayTurnOff()).toEqual([]);
  cleanup();

  await openHousehold(listening(false));
  expect(notHeard()).toEqual([]);
  await press("OK");
  expect(mayTurnOff()).toEqual([]);
  expect(isIdle()).toBe(true);
  cleanup();
  await openHousehold(listening(false));
  expect(mayTurnOff()).toEqual([]);
  cleanup();

  // In the areas and in the settings it stands once too.
  devices.hasCertificate = false;
  await openHousehold(listening(true));
  const missing = () =>
    screen.queryAllByText(/needs the certificate of your home/);
  expect(missing()).toHaveLength(1);
  await press("Show the areas");
  expect(missing()).toHaveLength(1);
  await press("Settings");
  expect(missing()).toHaveLength(1);
});

// jsdom plays nothing, as a browser that wants a touch first.
test("one bar says that an alarm needs a touch, until one is due or was missed", async () => {
  const needsTouch = () =>
    screen.queryAllByText("Heem can ring here after one touch.");
  const rings = (ring_state?: string): Message => [
    "device_copy.timer_rings",
    {
      rings: ring_state
        ? [
            {
              timer_id: "wake",
              timer_kind: "alarm",
              label: "Wake up",
              due_at: Date.now() - 60_000,
              minute_of_day: 420,
              due_since: Date.now() - 60_000,
              ring_state,
            },
          ]
        : [],
      has_timer_to_ring: true,
    },
  ];
  const household = await openHousehold(listening(true));
  await household.say(...rings());
  // The bar of the wake word waits for the same touch.
  expect(notHeard()).toHaveLength(1);
  expect(needsTouch()).toEqual([]);
  await press("Start listening");
  expect(needsTouch()).toHaveLength(1);
  await household.say(...rings("due"));
  expect(needsTouch()).toEqual([]);
  expect(screen.getByText(/^07:00 · Touch the screen/)).toBeTruthy();
  expect(isIdle()).toBe(true);
  cleanup();

  const personal = await openPage({
    "device_copy.identity_read": signedInAs,
    "device_copy.web_app_listening_read": listening(false),
  });
  await personal.say(...welcome("d1", "ada"));
  await personal.say(...rings());
  expect(needsTouch()).toHaveLength(1);
  await personal.say(...rings("missed"));
  expect(needsTouch()).toEqual([]);
  expect(screen.getByText("Missed at 07:00")).toBeTruthy();
  await press("Stop");
  expect(screen.queryByText("Missed at 07:00")).toBeNull();
  expect(personal.bodiesOf("device_copy.timer_stop")).toHaveLength(1);
  // Home removed it: what would ring is not this browser's any more.
  await personal.say(...rings("missed"));
  await personal.say(...welcome());
  expect(screen.queryByText("Missed at 07:00")).toBeNull();
});

test("a touch that began on the bar does not open the areas", async () => {
  await openHousehold(listening(true));
  // The bar goes during the touch, and the idle screen lies under the finger.
  fireEvent.pointerDown(screen.getByRole("button", { name: /^Start/ }));
  await press("Show the areas");
  expect(isIdle()).toBe(true);
  // Only that one click: the next may come from a key.
  await press("Show the areas");
  expect(isIdle()).toBe(false);
});

test("anyone can switch listening off on a household browser, also for the next page", async () => {
  devices.isAllowed = true;
  const page = await openHousehold(listening(true));
  expect(devices.openMicrophones).toBe(1);
  page.answers["device_copy.web_app_listening_choose"] = listening(false);
  await openHouseholdSettings();
  // This browser has no full screen.
  expect(screen.queryByRole("switch", { name: "Full screen" })).toBeNull();
  const hears = () =>
    screen.getByRole("switch", { name: "Hear the wake word" });
  await act(async () => {
    fireEvent.click(hears());
  });
  expect(page.bodiesOf("device_copy.web_app_listening_choose")).toEqual([
    { while_page_in_view: false },
  ]);
  expect(devices.openMicrophones).toBe(0);
  expect(notHeard()).toEqual([]);
  cleanup();

  await openHousehold(listening(false));
  expect(devices.openMicrophones).toBe(0);
  await openHouseholdSettings();
  expect(hears().getAttribute("aria-checked")).toBe("false");
});

test("a household browser that cannot read its switch says that it does not hear", async () => {
  devices.isAllowed = true;
  const read = "device_copy.web_app_listening_read";
  // The button reads again, and saves nothing over what may be stored.
  for (const isStoredOn of [false, true]) {
    const { answers, bodiesOf } = await openHousehold([
      "device_copy.read_failed",
      { reason: "other" },
    ]);
    expect(notHeard()).toHaveLength(1);
    await press("Start listening");
    expect(notHeard()).toHaveLength(1);
    expect(devices.openedMicrophones).toBe(0);

    answers[read] = listening(isStoredOn);
    await press("Start listening");
    expect(notHeard()).toEqual([]);
    expect(devices.isHeard).toBe(isStoredOn);
    expect(devices.openedMicrophones).toBe(isStoredOn ? 1 : 0);
    expect(bodiesOf("device_copy.web_app_listening_choose")).toEqual([]);
    cleanup();
  }
});

test("a page that is seen again opens no microphone until it knows that it has the place", async () => {
  devices.isAllowed = true;
  const locks = fakeLocks();
  const other = createTabPlace(locks.tab("other"), "place");
  await openPage(
    {
      "device_copy.identity_read": signedInAs,
      "device_copy.web_app_listening_read": listening(true),
    },
    undefined,
    welcome("d1", "ada"),
    createTabPlace(locks.tab("this"), "place"),
  );
  await waitFor(() => expect(devices.isHeard).toBe(true));
  const see = (state: DocumentVisibilityState) =>
    act(async () => {
      vi.spyOn(document, "visibilityState", "get").mockReturnValue(state);
      document.dispatchEvent(new Event("visibilitychange"));
    });
  try {
    await see("hidden");
    expect(devices.openMicrophones).toBe(0);
    await see("visible");
    await waitFor(() => expect(devices.isHeard).toBe(true));
    expect(devices.openedMicrophones).toBe(2);

    // Another tab takes the place, and this one was paused and hears nothing.
    await see("hidden");
    locks.pause("this");
    other.takeHere();
    await waitFor(() => expect(other.get().at).toBe("here"));
    await see("visible");
    await waitFor(() => expect(title()).toBe("Heem is open in another tab"));
    expect(devices.openedMicrophones).toBe(2);
  } finally {
    vi.restoreAllMocks();
    other.leave();
  }
});

test("a refused microphone is told in a call of a household browser too", async () => {
  devices.isRefused = true;
  const { say } = await openPage({ "device_copy.identity_read": ofHousehold });
  await say(...welcome("d1"));
  await say("assistants.assigned", {
    assistants: [{ assistant: "juno", name: "Juno", wake_phrases: [] }],
  });
  await press("Show the areas");
  await press("Assistant");
  await press("Talk to Juno");
  expect(screen.getAllByText(/^Heem may not use the microphone/)).toHaveLength(
    1,
  );
  expect(screen.getByText("No microphone")).toBeTruthy();
});

test("only a household browser plays the sound of a notification itself", async () => {
  const play = vi
    .spyOn(HTMLMediaElement.prototype, "play")
    .mockRejectedValue(new DOMException("", "NotAllowedError"));
  const soundOff: Message = [
    "device_copy.settings",
    {
      settings: [
        {
          owner: { type: "device", device: "d1" },
          setting_key: "other_sounds",
          value: false,
          version: 1,
        },
      ],
      waiting_changes: [],
    },
  ];
  const delivery = (id: string, arrival: string): Message => [
    "notifications.delivered",
    {
      delivery_id: id,
      arrival,
      notification: {
        notification_id: id,
        owner: { type: "household" },
        kind: "notification",
        source_name: "Juno",
        arrived_at: Date.now(),
        section: "needs_attention",
        needs_answer: false,
        seen_by: [],
        waiting_for_source: false,
        title: "Bins go out tonight",
      },
    },
  ];
  try {
    const page = await openPage({ "device_copy.identity_read": ofHousehold });
    await page.say(...welcome("d1"));
    const deliver = (id: string, arrival: string) =>
      page.say(...delivery(id, arrival));
    await deliver("one", "silent");
    await deliver("two", "spoken");
    expect(play).not.toHaveBeenCalled();
    await deliver("three", "sound");
    expect(play).toHaveBeenCalledOnce();
    // Home sends it again until it is confirmed.
    await deliver("three", "sound");
    page.answers["device_copy.settings_read"] = soundOff;
    await deliver("four", "sound");
    expect(play).toHaveBeenCalledOnce();
    cleanup();

    const personal = await openPage({
      "device_copy.identity_read": signedInAs,
    });
    await personal.say(...welcome("d1", "ada"));
    await personal.say(...delivery("five", "sound"));
    expect(play).toHaveBeenCalledOnce();
  } finally {
    play.mockRestore();
  }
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
  expect(bodiesOf("signin.ask_to_join")).toHaveLength(1);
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
    await say(...asked);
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
    expect(bodiesOf("signin.ask_to_join")).toHaveLength(2);
    expect(problem()).not.toBeNull();
    expect(bodiesOf("device_copy.waiting_registration_forget")).toEqual([]);

    expect(startOver()).toBeNull();
    await say(...asked);
    await press("Start over");
    await say("signin.withdrawn", {});
    expect(bodiesOf("device_copy.waiting_registration_forget")).toHaveLength(1);
    expect(loadAnew).toHaveBeenCalledOnce();
  } finally {
    vi.useRealTimers();
  }
});

test("a new connection forgets an invite that was accepted before asking an admin", async () => {
  const { say, answers, bodiesOf } = await openPage({
    "signin.methods_read": ["signin.methods", { has_google: false }],
    "signin.invite": ["signin.accepted", {}],
    "signin.ask_to_join": ["permission.denied", { reason: "" }],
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
  // The invite was taken, and the request with it was not.
  expect(title()).toBe("Enter your invite code");
  expect(bodiesOf("signin.ask_to_join")).toHaveLength(1);
  answers["signin.ask_to_join"] = asked;
  await press("Back");
  expect(bodiesOf("session.connect")).toEqual([]);
  await choose(/Ask an admin/);
  await press("Continue");
  expect(bodiesOf("session.connect")).toHaveLength(1);
  // It waits for the new connection.
  expect(bodiesOf("signin.ask_to_join")).toHaveLength(1);
  await say(...welcome());
  expect(bodiesOf("signin.ask_to_join")).toHaveLength(2);
  expect(bodiesOf("signin.invite")).toHaveLength(1);
  expect(title()).toBe("Waiting for approval");
});

test("a page that does not fit the server any more loads the newest", async () => {
  const { say, loadAnew, keptPage, bodiesOf } = await openPage({
    "device_copy.identity_read": signedInAs,
  });
  await say(...welcome("d1", "ada"));
  expect(keptPage.lookForNewer).toHaveBeenCalledOnce();
  await press("Chat");
  fireEvent.change(screen.getByRole("textbox", { name: /^Message/ }), {
    target: { value: "Hello" },
  });
  await say("session.update_needed", { behind: "app" });
  expect(button("Try again")).not.toBeNull();
  await say("session.connect_failed", {});
  // With words in Chat it asks first, as Load does.
  await press("Try again");
  expect(chatQuestion()).toBeTruthy();
  await press("Stay");
  expect(keptPage.loadNewest).not.toHaveBeenCalled();
  await press("Try again");
  await loadWithoutSending();
  await waitFor(() => expect(keptPage.loadNewest).toHaveBeenCalledOnce());
  const [{ mayLoad }] = keptPage.loadNewest.mock.calls[0] as unknown as [
    { mayLoad: () => boolean },
  ];
  expect(mayLoad()).toBe(true);
  expect(loadAnew).not.toHaveBeenCalled();
  expect(bodiesOf("session.connect")).toEqual([]);
  expect(bodiesOf("session.retry")).toEqual([]);
});

const olderHome: Message = [
  "session.connect_failed",
  { failure: "older_server" },
];

const homeAway: Message = [
  "session.connect_failed",
  { failure: "unreachable" },
];
/** Of a tab in a browser with Web Locks. */
const lockedPlace = () => createTabPlace(fakeLocks().tab("this"), "place");

test("a browser that is not set up goes back to an older home, once by itself", async () => {
  // Somebody types in the set-up.
  const first = await openPage(
    { "signin.methods_read": ["signin.methods", { has_google: false }] },
    undefined,
    undefined,
    lockedPlace(),
  );
  await waitFor(() => expect(title()).toBe("Heem"));
  await first.say(...welcome());
  await press("Get started");
  await first.say("session.connect_failed", { failure: "unreachable" });
  expect(first.clearCopy).not.toHaveBeenCalled();
  await first.say(...olderHome);
  await waitFor(() => expect(first.loadAnew).toHaveBeenCalledOnce());
  expect(first.clearCopy).toHaveBeenCalledOnce();
  expect(first.keptPage.forget).toHaveBeenCalledOnce();
  cleanup();

  // It did not help: the next page of this tab waits for a press.
  const second = await openPage(
    { "session.connect": homeAway },
    undefined,
    undefined,
    lockedPlace(),
  );
  await waitFor(() => expect(title()).toBe("Heem"));
  await second.say(...olderHome);
  await second.say(...olderHome);
  expect(title()).toBe("Home cannot be reached");
  // Home went away since: the kept page is all there is.
  await press("Try again");
  await second.say(...olderHome);
  expect(second.clearCopy).not.toHaveBeenCalled();
  expect(second.keptPage.forget).not.toHaveBeenCalled();

  second.answers["session.connect"] = olderHome;
  second.clearCopy.mockRejectedValueOnce(new Error());
  await press("Try again");
  await waitFor(() => expect(title()).toBe("This device could not be cleared"));
  // Home's page has a way out of its own.
  expect(second.keptPage.forget).toHaveBeenCalledOnce();
  expect(second.loadAnew).not.toHaveBeenCalled();
});

test("without Web Locks a browser goes back to an older home only at a press", async () => {
  const { say, clearCopy, keptPage, loadAnew } = await openPage({
    "session.connect": olderHome,
  });
  await say(...olderHome);
  expect(clearCopy).not.toHaveBeenCalled();
  await press("Try again");
  await waitFor(() => expect(loadAnew).toHaveBeenCalledOnce());
  expect(clearCopy).toHaveBeenCalledOnce();
  expect(keptPage.forget).toHaveBeenCalledOnce();
});

test("an older home that is heard before the stored sign-in is read clears nothing", async () => {
  const { clearCopy, keptPage, loadAnew } = await openPage(
    { "device_copy.identity_read": signedInAs },
    undefined,
    olderHome,
    lockedPlace(),
  );
  await waitFor(() => expect(isInApp()).toBe(true));
  expect(isHomeOlder()).toBe(true);
  expect(clearCopy).not.toHaveBeenCalled();
  expect(keptPage.forget).not.toHaveBeenCalled();
  expect(loadAnew).not.toHaveBeenCalled();
});

test.each([
  ["of a person", { "device_copy.identity_read": signedInAs }],
  ["of the household", { "device_copy.identity_read": ofHousehold }],
  ["that waits", { "device_copy.waiting_registration_read": waits }],
])("a browser %s keeps everything at an older home", async (_, kept) => {
  const { say, clearCopy, keptPage, loadAnew } = await openPage(kept);
  await say(...olderHome);
  await press("Try again");
  await say(...olderHome);
  expect(clearCopy).not.toHaveBeenCalled();
  expect(keptPage.forget).not.toHaveBeenCalled();
  expect(loadAnew).not.toHaveBeenCalled();
  // Home may have a newer page again.
  expect(keptPage.lookForNewer).toHaveBeenCalledOnce();
});

test("nothing is cleared for an older home in a tab without the place, or before a reset", async () => {
  const lost = await openPage(
    { "session.connect": olderHome },
    undefined,
    undefined,
    {
      ...createTabPlace(undefined, "place"),
      has: async () => false,
      holdsLock: async () => false,
    },
  );
  await lost.say(...olderHome);
  await press("Try again");
  expect(lost.clearCopy).not.toHaveBeenCalled();
  cleanup();

  const { say, clearCopy, keptPage, loadAnew } = await openPage(
    { "session.connect": olderHome },
    undefined,
    undefined,
    lockedPlace(),
  );
  await waitFor(() => expect(title()).toBe("Heem"));
  // By another tab.
  noteReset("reset");
  await say(...olderHome);
  expect(loadAnew).not.toHaveBeenCalled();
  // The page after it finishes the reset.
  await press("Try again");
  await waitFor(() => expect(loadAnew).toHaveBeenCalledOnce());
  expect(clearCopy).not.toHaveBeenCalled();
  expect(keptPage.forget).not.toHaveBeenCalled();
});

test("after a removal nothing shows, and the page waits until that is stored", async () => {
  vi.useFakeTimers();
  try {
    const forget = "device_copy.waiting_registration_forget";
    const { say, answers, loadAnew } = await openPage({
      "device_copy.identity_read": signedInAs,
      [forget]: ["device_copy.read_failed", { reason: "full" }],
    });
    await say(...welcome("d1", "ada"));
    expect(screen.queryAllByText("Ada")).not.toEqual([]);
    await say(...welcome());
    expect(isInApp()).toBe(false);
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
    "signin.ask_to_join": asked,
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
    "signin.ask_to_join": asked,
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
  expect(title()).toBe("Heem could not save this");
  answers["device_copy.waiting_registration_save"] = waits;
  await press("Try again");
  expect(title()).toBe("Waiting for approval");
  expect(screen.getByText("47")).toBeTruthy();
  // Before the approval it may not read what the household has.
  expect(bodiesOf("rooms.list")).toEqual([]);
  expect(bodiesOf("signin.devices_list")).toEqual([]);
  await say(...approved);
  expect(title()).toBe("Name this device");
  expect(bodiesOf("signin.devices_list")).toHaveLength(1);
  expect(bodiesOf("device_copy.waiting_registration_save")).toEqual([
    registration,
    registration,
  ]);
});

test("a sign-in that is not stored is stored again, and then the set-up goes on", async () => {
  const { say, answers, bodiesOf } = await openPage({
    "device_copy.enrolment_read": voice(),
  });
  await say(...welcome());
  await say("signin.not_saved", {});
  expect(title()).toBe("Heem could not save this");
  answers["session.keep_sign_in_again"] = ["signin.not_saved", {}];
  await press("Try again");
  expect(title()).toBe("Heem could not save this");
  expect(bodiesOf("session.page_location")).toEqual([]);

  answers["session.keep_sign_in_again"] = granted;
  answers["device_copy.identity_read"] = signedInAs;
  await press("Try again");
  expect(isAtVoiceStep()).toBe(true);
  await skipVoiceStep();
  expect(isInApp()).toBe(true);
});

test.each([
  ["full", "Heem could not save this"],
  ["no_storage", "Heem could not save this"],
  ["damaged", "Heem cannot open what this browser saved"],
  ["place_taken", "Heem is open in another tab"],
  ["other", "Heem could not start"],
] as const)("a copy that does not open (%s) is told", async (reason, words) => {
  const { end, open, loadAnew, keptPage } = await openPage();
  await end((events) => events.onOpenFailed({ reason, message: "" }));
  expect(title()).toBe(words);
  if (reason === "place_taken") {
    await press("Use here");
    expect(open).toHaveBeenCalledTimes(2);
  } else if (reason === "other") {
    await press("Try again");
    expect(keptPage.loadNewest).toHaveBeenCalledWith({ isBroken: true });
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

/** Opens the settings and confirms one of the dangerous actions. */
async function confirm(action: "Reset this app" | "Sign out", word: string) {
  const row = () => button(new RegExp(`^${action}.`));
  if (!row() && !screen.queryByPlaceholderText("Type it here")) {
    await press("Settings");
    // In the settings of the app it is one of the groups.
    if (button("Dangerous actions")) await press("Dangerous actions");
  }
  const closed = row();
  if (closed) await act(async () => fireEvent.click(closed));
  fireEvent.change(screen.getByPlaceholderText("Type it here"), {
    target: { value: word },
  });
  await press(action);
}

test("a reset without home clears what the web app keeps, and nothing of the admin panel", async () => {
  localStorage.setItem("heem.glance_bars.d1", "[]");
  sessionStorage.setItem("heem.tab", "the panel's sign-in");
  const { say, clearCopy, loadAnew, bodiesOf } = await openPage({
    "device_copy.identity_read": signedInAs,
    "session.forget_sign_in": ["session.forget_sign_in", {}],
  });
  await say("session.connect_failed", {});
  await confirm("Sign out", "Sign out");
  expect(
    screen.getByText("Home cannot be reached. Nothing was cleared."),
  ).toBeTruthy();
  await press("Keep");
  expect(clearCopy).not.toHaveBeenCalled();

  await confirm("Reset this app", "Reset");
  expect(bodiesOf("devices.revoke")).toEqual([]);
  expect(clearCopy).toHaveBeenCalledOnce();
  expect(loadAnew).toHaveBeenCalledOnce();
  expect(Object.keys(localStorage)).toEqual([]);
  expect(Object.keys(sessionStorage)).toEqual(["heem.tab"]);
});

test.each([
  ["Reset this app", "Reset"],
  ["Sign out", "Sign out"],
] as const)(
  "nothing rings any more once it begins: %s",
  async (action, word) => {
    alarm.canPlay = true;
    HTMLDialogElement.prototype.showModal ??= () => {};
    HTMLDialogElement.prototype.close ??= () => {};
    // The core does not answer that the sign-in is forgotten, so the rest waits.
    const { say, end, clearCopy, bodiesOf } = await openPage({
      "device_copy.identity_read": signedInAs,
      "devices.revoke": ["devices.done", { device: "d1" }],
    });
    await say(...welcome("d1", "ada"));
    const due_at = Date.now();
    const ring = {
      timer_id: "wake",
      timer_kind: "alarm",
      label: "Wake up",
      due_at,
      due_since: due_at,
      ring_state: "due",
    };
    await say("device_copy.timer_rings", {
      rings: [ring],
      has_timer_to_ring: true,
    });
    const sounding = () => bodiesOf("device_copy.timers_sounding");
    await waitFor(() => expect(sounding()).toHaveLength(1));
    expect(alarm.isOn).toBe(true);

    await end((events) => events.onOwnRemoval("removed"));
    await confirm(action, word);
    expect(clearCopy).not.toHaveBeenCalled();
    expect(alarm.isOn).toBe(false);
    expect(sounding().at(-1)).toEqual({ sounding_rings: [] });
    expect(screen.queryByText("Wake up")).toBeNull();
  },
);

test("a sign-out that is not cleared is only cleared again, also by a new page", async () => {
  const refuse = async () => {
    throw new Error("full");
  };
  const { say, end, clearCopy, loadAnew, bodiesOf } = await openPage(
    {
      "device_copy.identity_read": signedInAs,
      "session.forget_sign_in": ["session.forget_sign_in", {}],
      "devices.revoke": ["devices.done", { device: "d1" }],
    },
    vi.fn(refuse),
  );
  await say(...welcome("d1", "ada"));
  await end((events) => events.onOwnRemoval("removed"));
  await confirm("Sign out", "Sign out");
  expect(screen.getByText(/This browser did not clear it/)).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Back" })).toBeNull();
  await confirm("Sign out", "Sign out");
  expect(clearCopy).toHaveBeenCalledTimes(2);
  expect(bodiesOf("devices.revoke")).toEqual([
    { device: "d1", keeps_device: true },
  ]);
  expect(loadAnew).not.toHaveBeenCalled();
  cleanup();

  // Loaded anew by hand: the old copy is not opened.
  const again = await openPage({}, vi.fn(refuse));
  expect(title()).toBe("This device could not be cleared");
  expect(again.open).not.toHaveBeenCalled();
  cleanup();
  const cleared = await openPage();
  expect(cleared.clearCopy).toHaveBeenCalledOnce();
  expect(cleared.open).toHaveBeenCalledOnce();
  cleanup();
  expect((await openPage()).clearCopy).not.toHaveBeenCalled();
});

test("a sign-out goes on when the core connects again and home knows it no more", async () => {
  vi.useFakeTimers();
  try {
    // The core does not answer that the sign-in is forgotten.
    const { say, end, clearCopy, loadAnew, bodiesOf } = await openPage(
      {
        "device_copy.identity_read": signedInAs,
        "devices.revoke": ["devices.done", { device: "d1" }],
      },
      vi.fn(async () => {
        throw new Error("full");
      }),
    );
    await say(...welcome("d1", "ada"));
    await end((events) => events.onOwnRemoval("removed"));
    await confirm("Sign out", "Sign out");
    await say("session.connect_failed", {});
    await say(...welcome());
    expect(bodiesOf("device_copy.waiting_registration_forget")).toEqual([]);
    expect(clearCopy).not.toHaveBeenCalled();
    await act(() => vi.advanceTimersByTimeAsync(5_000));
    expect(clearCopy).toHaveBeenCalledOnce();
    expect(screen.getByText(/This browser did not clear it/)).toBeTruthy();
    expect(loadAnew).not.toHaveBeenCalled();
  } finally {
    vi.useRealTimers();
  }
});

test("a core that breaks during a reset does not hide that it is not cleared", async () => {
  // The core never answers that the sign-in is forgotten.
  const { say, end, clearCopy } = await openPage(
    { "device_copy.identity_read": signedInAs },
    vi.fn(async () => {
      throw new Error("other");
    }),
  );
  await say("session.connect_failed", {});
  await confirm("Reset this app", "Reset");
  expect(clearCopy).not.toHaveBeenCalled();
  await end((events) => events.onBroken());
  expect(clearCopy).toHaveBeenCalledOnce();
  expect(screen.getByText(/This browser did not clear it/)).toBeTruthy();
  expect(title()).toBe("Settings");
});

test("a reset of a household browser replaces an attempt that hangs", async () => {
  vi.useFakeTimers();
  try {
    // The core's first attempt says nothing at all, and home is in reach.
    const { say, clearCopy, bodiesOf } = await openPage({
      "device_copy.identity_read": ofHousehold,
    });
    await openHouseholdSettings();
    await act(() => vi.advanceTimersByTimeAsync(10_000));
    await confirm("Reset this app", "Reset");
    expect(bodiesOf("session.connect")).toEqual([
      { address: window.location.host },
    ]);
    // Longer than the hanging attempt had left, and within the new one's time.
    await act(() => vi.advanceTimersByTimeAsync(14_000));
    // Nothing else connects meanwhile, which would cut this attempt off.
    expect(bodiesOf("session.connect")).toHaveLength(1);
    await say(...welcome("d1"));
    expect(
      screen.getByText("An admin has to confirm again. Nothing was cleared."),
    ).toBeTruthy();
    await act(() => vi.advanceTimersByTimeAsync(60_000));
    expect(clearCopy).not.toHaveBeenCalled();
    expect(Object.keys(localStorage)).toEqual([]);
  } finally {
    vi.useRealTimers();
  }
});

test("a household browser on an outdated page is not reset, but loaded anew", async () => {
  vi.useFakeTimers();
  try {
    const { say, clearCopy, keptPage } = await openPage({
      "device_copy.identity_read": ofHousehold,
      "session.connect": ["session.connect_failed", {}],
    });
    await say("session.connect_failed", {});
    await openHouseholdSettings();
    await act(() => vi.advanceTimersByTimeAsync(10_000));
    expect(screen.queryByText("Reset this app")).not.toBeNull();

    // The server was updated meanwhile.
    await say("session.update_needed", { behind: "app" });
    await say("session.connect_failed", {});
    await act(() => vi.advanceTimersByTimeAsync(10_000));
    expect(screen.queryByText("Reset this app")).toBeNull();
    await press("Try again");
    await act(() => vi.advanceTimersByTimeAsync(0));
    expect(keptPage.loadNewest).toHaveBeenCalledOnce();
    expect(clearCopy).not.toHaveBeenCalled();

    // Home is really away now: anyone may reset it, and only the core tries.
    await say(...homeAway);
    expect(screen.queryByText("Reset this app")).not.toBeNull();
    await press("Try again");
    expect(keptPage.loadNewest).toHaveBeenCalledOnce();
  } finally {
    vi.useRealTimers();
  }
});

const isHomeOlder = () =>
  screen.queryAllByText(
    "Home runs an older version. Your changes wait here until home is updated.",
  ).length === 1;

test("a household browser whose home is older is not reset, until home is really away", async () => {
  vi.useFakeTimers();
  try {
    const { say, answers, clearCopy } = await openPage({
      "device_copy.identity_read": ofHousehold,
      // What the attempt that the press makes is answered with.
      "session.connect": olderHome,
    });
    await say(...homeAway);
    await openHouseholdSettings();
    await act(() => vi.advanceTimersByTimeAsync(10_000));
    await confirm("Reset this app", "Reset");
    await act(() => vi.advanceTimersByTimeAsync(1_000));
    expect(clearCopy).not.toHaveBeenCalled();

    // Known before the press, it is not offered.
    expect(isHomeOlder()).toBe(true);
    expect(screen.queryByText("Reset this app")).toBeNull();
    await say(...homeAway);
    expect(isHomeOlder()).toBe(false);
    answers["session.connect"] = homeAway;
    await confirm("Reset this app", "Reset");
    // The core does not answer that the sign-in is forgotten.
    await act(() => vi.advanceTimersByTimeAsync(10_000));
    expect(clearCopy).toHaveBeenCalledOnce();
  } finally {
    vi.useRealTimers();
  }
});

test("the bar about an older home follows the last attempt, and tries again at once", async () => {
  const { say, bodiesOf, clearCopy, keptPage } = await openPage({
    "device_copy.identity_read": signedInAs,
  });
  await say(...olderHome);
  expect(isHomeOlder()).toBe(true);
  await press("Try again");
  expect(bodiesOf("session.retry")).toHaveLength(1);
  await say(...homeAway);
  expect(isHomeOlder()).toBe(false);
  expect(screen.getAllByText(/^Home cannot be reached\./)).not.toEqual([]);
  // A browser that is set up never drops its page or its copy by itself.
  expect(clearCopy).not.toHaveBeenCalled();
  expect(keptPage.forget).not.toHaveBeenCalled();
});

const firstCopy: Record<string, Message> = {
  "device_copy.sync_state_read": [
    "device_copy.sync_state",
    { copy_up_to_date_at: 1, waiting_changes: [], refused_changes: [] },
  ],
};
/** Why this browser gives no microphone: its bar stays. */
const noMicrophone = () =>
  screen.queryAllByText(/needs the certificate of your home/);
const newerPage = () => screen.queryAllByText("Heem 0.0.2 is ready");
const readyBar = () =>
  screen.queryAllByText("Heem now opens without home too.");
const withoutHomeLine = () => screen.queryAllByText("Opens without home");

test("that Heem opens without home is said once, and stays in the settings", async () => {
  const { say, keep } = await openPage({
    "device_copy.identity_read": signedInAs,
    ...firstCopy,
  });
  await say(...welcome("d1", "ada"));
  expect(readyBar()).toEqual([]);
  await keep({ isWhole: true });
  expect(readyBar()).toHaveLength(1);
  await say(...homeAway);
  expect(readyBar()).toEqual([]);
  await say(...welcome("d1", "ada"));
  await press("OK");
  expect(readyBar()).toEqual([]);
  await press("Settings");
  expect(withoutHomeLine()).toHaveLength(1);
  await keep({ isWhole: false });
  expect(withoutHomeLine()).toEqual([]);
  cleanup();

  history.replaceState(null, "", "/app/");
  const household = await openPage({
    "device_copy.identity_read": ofHousehold,
    ...firstCopy,
  });
  await household.say(...welcome("d1"));
  await household.keep({ isWhole: true });
  expect(readyBar()).toEqual([]);
  await openHouseholdSettings();
  expect(withoutHomeLine()).toHaveLength(1);
});

test("a newer page is offered before a bar that stays, and that it is ready comes last", async () => {
  devices.hasCertificate = false;
  const { say, keep, keptPage } = await openPage({
    "device_copy.identity_read": ofHousehold,
    "device_copy.web_app_listening_read": listening(true),
    ...firstCopy,
  });
  await keep({ isWhole: true, newerVersion: "0.0.2" });
  await say(...homeAway);
  expect(button("Try again")).toBeTruthy();
  expect(newerPage()).toEqual([]);
  await say(...welcome("d1"));
  expect(isIdle()).toBe(true);
  const isOnlyNewer = () => {
    expect(newerPage()).toHaveLength(1);
    expect(noMicrophone()).toEqual([]);
    expect(mayTurnOff()).toEqual([]);
    expect(readyBar()).toEqual([]);
  };
  isOnlyNewer();

  let stays = () => {};
  keptPage.loadNewest.mockReturnValueOnce(
    new Promise<void>((resolve) => {
      stays = resolve;
    }),
  );
  await press("Load");
  expect(keptPage.loadNewest).toHaveBeenCalledOnce();
  expect(button("Load")?.getAttribute("aria-busy")).toBe("true");
  await act(async () => stays());
  expect(button("Load")?.getAttribute("aria-busy")).not.toBe("true");
  await press("Show the areas");
  isOnlyNewer();
  // Without one the others come, one at a time.
  await keep({ isWhole: true });
  expect(noMicrophone()).toHaveLength(1);
  expect(readyBar()).toEqual([]);
});

test("a call that was lost is told before a newer page, on a household page too", async () => {
  const { say, keep } = await openPage({
    "device_copy.identity_read": ofHousehold,
  });
  await say(...welcome("d1"));
  await say("assistants.assigned", {
    assistants: [{ assistant: "juno", name: "Juno", wake_phrases: [] }],
  });
  await press("Show the areas");
  await press("Assistant");
  await press("Talk to Juno");
  await say("session.connect_failed", {});
  await keep({ isWhole: true, newerVersion: "0.0.2" });
  await say(...welcome("d1"));
  expect(lost()).toBeTruthy();
  expect(newerPage()).toEqual([]);
  // The settings cover that bar, and no other takes its place.
  await press("Settings");
  expect(newerPage()).toEqual([]);
});

test("a household page does not go idle while it asks about words in Chat", async () => {
  vi.useFakeTimers();
  try {
    const { say, keep } = await openPage({
      "device_copy.identity_read": ofHousehold,
    });
    await say(...welcome("d1"));
    await keep({ isWhole: true, newerVersion: "0.0.2" });
    await press("Show the areas");
    await press("Chat");
    const field = () =>
      screen.getByRole<HTMLInputElement>("textbox", { name: /^Message/ });
    fireEvent.change(field(), { target: { value: "Hello" } });
    await press("Load");
    await act(() => vi.advanceTimersByTimeAsync(200_000));
    expect(chatQuestion()).toBeTruthy();
    await press("Stay");
    expect(field().value).toBe("Hello");
    // After the answer it goes idle as ever.
    await act(() => vi.advanceTimersByTimeAsync(60_000));
    expect(isIdle()).toBe(true);
  } finally {
    vi.useRealTimers();
  }
});

test("a newer page is not offered during a call or a spoken conversation", async () => {
  const { say, keep } = await startCall();
  await keep({ isWhole: true, newerVersion: "0.0.2" });
  expect(newerPage()).toEqual([]);
  await press("End");
  expect(newerPage()).toHaveLength(1);
  await say("voice.closed", {});
  // Listening on after an answer, and an end that is only told by the state.
  await say("voice.state", { state: "follow_up" });
  expect(newerPage()).toEqual([]);
  await say("voice.state", { state: "idle" });
  expect(newerPage()).toHaveLength(1);
});

test("a wake word stops an update that is under way, before any word is written", async () => {
  devices.isAllowed = true;
  const page = await openHousehold(listening(true));
  await page.keep({ isWhole: true, newerVersion: "0.0.2" });
  // It only listens for the wake word.
  expect(devices.isHeard).toBe(true);
  await page.say("voice.state", { state: "idle" });
  const { mayLoad, stays } = await pressLoad(page);
  expect(mayLoad?.()).toBe(true);

  await page.say("voice.state", { state: "listening" });
  expect(mayLoad?.()).toBe(false);
  await stays();
  expect(newerPage()).toEqual([]);

  // Woken again while the first one closed: home tells the state once more.
  await page.say("voice.closed", {});
  await page.say("voice.state", { state: "listening" });
  expect(newerPage()).toEqual([]);
  await page.say("voice.closed", {});
  expect(newerPage()).toHaveLength(1);

  await page.say("voice.state", { state: "thinking" });
  await page.say(...homeAway);
  await page.say(...welcome("d1"));
  expect(newerPage()).toHaveLength(1);
});

/** Presses Load. `stays` ends it as the page does that is not loaded anew. */
async function pressLoad({ keptPage }: Awaited<ReturnType<typeof openPage>>) {
  let stays = () => {};
  keptPage.loadNewest.mockImplementationOnce(
    () =>
      new Promise<void>((resolve) => {
        stays = resolve;
      }),
  );
  await press("Load");
  await act(() => new Promise((resolve) => setTimeout(resolve)));
  const [options] = (keptPage.loadNewest.mock.calls.at(-1) ??
    []) as unknown as [{ mayLoad: () => boolean }?];
  return { mayLoad: options?.mayLoad, stays: () => act(async () => stays()) };
}

test("a recording that starts while the newer page comes in is not ended by it", async () => {
  const page = await openPage({
    "device_copy.identity_read": signedInAs,
    "device_copy.enrolment_read": voice(),
    "device_copy.closed_cards_read": noCards,
  });
  await page.say(...welcome("d1", "ada"));
  await page.keep({ isWhole: true, newerVersion: "0.0.2" });
  const { mayLoad, stays } = await pressLoad(page);
  expect(mayLoad?.()).toBe(true);

  await press("Assistant");
  await press("Record");
  await press("Start");
  expect(devices.openMicrophones).toBe(1);
  expect(mayLoad?.()).toBe(false);
  await stays();
  expect(newerPage()).toEqual([]);

  await press("Pause");
  expect(mayLoad?.()).toBe(false);
  await press("Stop");
  // The one on the sheet, which is over the other.
  const stops = screen.getAllByRole("button", { name: "Stop" });
  await act(async () => {
    fireEvent.click(stops[stops.length - 1]);
  });
  expect(mayLoad?.()).toBe(true);
  expect(newerPage()).toHaveLength(1);
});

const question = () => screen.queryByText("Save your changes?");
const chatQuestion = () =>
  screen.queryByRole("dialog", { name: "Load without sending?" });
/** The button of the question, not that of the bar behind it. */
const loadWithoutSending = () =>
  act(async () => {
    const sheet = within(chatQuestion() as HTMLElement);
    fireEvent.click(sheet.getByRole("button", { name: "Load" }));
  });

test.each([
  ["a person", signedInAs, ["d1", "ada"]],
  ["the household", ofHousehold, ["d1"]],
] as const)(
  "Load asks about words in Chat before anything takes over, on a page of %s",
  async (_, identity, device) => {
    const page = await openPage({ "device_copy.identity_read": identity });
    await page.say(...welcome(...device));
    await page.keep({ isWhole: true, newerVersion: "0.0.2" });
    if (identity === ofHousehold) await press("Show the areas");
    await press("Chat");
    const field = () =>
      screen.getByRole<HTMLInputElement>("textbox", { name: /^Message/ });
    fireEvent.change(field(), { target: { value: "Hello" } });

    await press("Load");
    expect(chatQuestion()).toBeTruthy();
    expect(button("Save")).toBeNull();
    await press("Stay");
    expect(page.keptPage.loadNewest).not.toHaveBeenCalled();
    expect(field().value).toBe("Hello");
    expect(newerPage()).toHaveLength(1);

    await press("Load");
    await loadWithoutSending();
    await waitFor(() =>
      expect(page.keptPage.loadNewest).toHaveBeenCalledOnce(),
    );
    expect(field().value).toBe("");
    const event = new Event("beforeunload", { cancelable: true });
    window.dispatchEvent(event);
    expect(event.defaultPrevented).toBe(false);
  },
);

test("Load asks about an open sheet with its own question", async () => {
  const page = await openPage({ "device_copy.identity_read": ofHousehold });
  await page.say(...welcome("d1"));
  await page.keep({ isWhole: true, newerVersion: "0.0.2" });
  await press("Show the areas");
  await press("Lists");
  await press("New list");
  fireEvent.change(screen.getByLabelText("Name"), {
    target: { value: "Weekend trip" },
  });
  await press("Load");
  expect(question()).toBeTruthy();
  expect(page.keptPage.loadNewest).not.toHaveBeenCalled();
  await press("Discard");
  await waitFor(() => expect(page.keptPage.loadNewest).toHaveBeenCalledOnce());
  const [{ mayLoad }] = page.keptPage.loadNewest.mock.calls[0] as unknown as [
    { mayLoad: () => boolean },
  ];
  expect(mayLoad()).toBe(true);
});

test("a household page asks before typed words are lost with it", async () => {
  const { say } = await openPage({ "device_copy.identity_read": ofHousehold });
  await say(...welcome("d1"));
  const isAskedToStay = () => {
    const event = new Event("beforeunload", { cancelable: true });
    window.dispatchEvent(event);
    return event.defaultPrevented;
  };
  await press("Show the areas");
  await press("Chat");
  expect(isAskedToStay()).toBe(false);
  fireEvent.change(screen.getByRole("textbox", { name: /^Message/ }), {
    target: { value: "Hello" },
  });
  expect(isAskedToStay()).toBe(true);
});

test("a household browser within reach of home asks for an admin first", async () => {
  const { say } = await openPage({
    "device_copy.identity_read": ofHousehold,
  });
  await say(...welcome("d1"));
  await openHouseholdSettings();
  expect(screen.queryByText("Reset this app")).toBeNull();
  expect(screen.getByRole("button", { name: "For an admin" })).toBeTruthy();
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
    const { say, keptPage } = await openPage({
      "device_copy.identity_read": signedInAs,
    });
    act(() => vi.advanceTimersByTime(START_WAIT_MS));
    await press("Try again");
    await act(() => vi.advanceTimersByTimeAsync(0));
    expect(keptPage.loadNewest).toHaveBeenCalledOnce();
    await say(...welcome("d1", "ada"));
    expect(button("Try again")).toBeNull();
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
  expect(isInApp()).toBe(true);
});
