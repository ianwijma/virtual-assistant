import {
  createBridge,
  type DeviceWebAppListening,
  type Envelope,
  type ExistingDevice,
  type Register,
} from "@heem/bridge";
import type { CoreSound } from "@heem/bridge/core-sound";
import type { SavedCopyBridge } from "@heem/bridge/saved-copy-worker";
import type { CoreEvents } from "./bridge";
import { answerFakeWords, fakeHomeAnswers, sayFakeHome } from "./fakeHome";

/** The code that this home takes, mailed or as an invite. */
const RIGHT_CODE = "123456";

/** An admin approves a household device after this, unless it is to wait. */
const APPROVAL_MS = 3000;

const fakeRooms = ["Bedroom", "Kitchen", "Living room", "Study"].map(
  (room_name, place) => ({ room: String(place), room_name }),
);

/** In the list, and removed by the time that it is chosen. */
const GONE_DEVICE = "old-laptop";

const added = (month: number, day: number) =>
  new Date(new Date().getFullYear() - 1, month - 1, day).getTime();

/** The devices whose place a new one may take. */
const fakeDevices: ExistingDevice[] = [
  {
    device: "iphone",
    device_name: "iPhone",
    room_name: "Living room",
    form: "web_app",
    registered_at: added(12, 12),
    connected: true,
  },
  {
    device: "old-iphone",
    device_name: "iPhone",
    room_name: "Bedroom",
    form: "phone",
    registered_at: added(11, 3),
    connected: false,
  },
  {
    device: "ipad",
    device_name: "iPad",
    room_name: "Kitchen",
    form: "tablet",
    registered_at: added(10, 21),
    connected: false,
  },
  {
    device: "macbook",
    device_name: "MacBook",
    room_name: "Study",
    form: "desktop",
    registered_at: added(9, 8),
    connected: true,
  },
  {
    device: GONE_DEVICE,
    device_name: "Old laptop",
    form: "desktop",
    registered_at: added(2, 17),
    connected: false,
  },
];

/** Nobody speaks here, and what the page hears goes nowhere. */
const silentSound: CoreSound = {
  join() {},
  leave() {},
  listen() {},
  microphoneQuiet() {},
  startTake() {},
  endRecording() {},
  onRecorded: () => () => {},
};

/**
 * Stands in for the core and its home on the dev server and in tests.
 * `?state=` says how the browser is: not set up when it is left out, or one of
 * `unfinished`, `away`, `personal`, `household`, `waiting`, `waiting_silent`
 * (home does not take the request back), `approved` (with its name left to
 * choose), `refused`, `full`, `not_saved` (at the
 * end of the set-up), `damaged` and `other` (no core). `personal_away`,
 * `household_away` and `waiting_away` are the same without home, and with `_older`
 * home runs an older version. `personal_newer` and `personal_ready`, and the same
 * of `household`, are in `keptPage/fakeKeptPage.ts`. What a personal browser shows
 * is in `fakeHome.ts`.
 */
export function openFakeCore(
  asked: string,
  events: CoreEvents,
): SavedCopyBridge {
  const isHomeOlder = asked.endsWith("older");
  const isAway = asked.endsWith("away") || isHomeOlder;
  const state = asked.replace(/_(away|older|newer|ready)$/, "");
  let receive: (text: string) => void = () => {};
  let nextId = 1;
  let trySaving = 0;
  let hasConfirmed = false;
  let nextLine = 1;
  let listening: DeviceWebAppListening = {
    while_page_in_view: state === "household",
  };
  const say = (type: string, body: unknown, re?: number) => {
    const envelope: Envelope = { type, id: nextId++, body, re };
    queueMicrotask(() => receive(JSON.stringify(envelope)));
  };
  const isSetUp = state === "personal" || state === "household";
  const registration = { waiting_token: "token" };
  const granted = { credential: "secret", device: "device" };
  let identity: object = isSetUp ? { device_id: "device" } : {};
  if (state === "personal") identity = { ...identity, person_id: "ada" };
  if (state === "household") identity = { ...identity, household: true };

  const answers: Record<string, (body: never, id: number) => void> = {
    "device_copy.identity_read": (_, id) =>
      say("device_copy.identity", identity, id),
    "device_copy.people_read": (_, id) =>
      say(
        "device_copy.people",
        { people: [{ person_id: "ada", name: "Ada", has_photo: false }] },
        id,
      ),
    "device_copy.waiting_registration_read": (_, id) =>
      say(
        "device_copy.waiting_registration",
        /^(waiting|approved|refused)/.test(state) ? { registration } : {},
        id,
      ),
    "device_copy.waiting_registration_save": (body, id) =>
      say("device_copy.waiting_registration", { registration: body }, id),
    "device_copy.waiting_registration_forget": (_, id) =>
      say("device_copy.waiting_registration", {}, id),
    "signin.withdraw": (_, id) => {
      if (state !== "waiting_silent") say("signin.withdrawn", {}, id);
    },
    "signin.methods_read": (_, id) =>
      say("signin.methods", { has_google: false }, id),
    "signin.email": (_, id) => say("signin.code_sent", {}, id),
    "signin.code": ({ code }: { code: string }, id) => checkCode(code, id),
    "signin.invite": ({ code }: { code: string }, id) => checkCode(code, id),
    "rooms.list": (_, id) => say("rooms.listed", { rooms: fakeRooms }, id),
    "signin.ask_to_join": (_, id) => {
      if (state === "refused") {
        say("signin.refused", { reason: "not_approved" }, id);
      } else if (state === "approved") say("signin.approved", registration, id);
      else {
        say("signin.waiting", { ...registration, match_number: 47 }, id);
        if (state.startsWith("waiting")) return;
        setTimeout(() => say("signin.approved", registration), APPROVAL_MS);
      }
    },
    "signin.devices_list": (_, id) =>
      say("signin.devices", { devices: fakeDevices }, id),
    "signin.register": ({ kind, existing_device }: Register, id) => {
      if (existing_device === GONE_DEVICE) {
        say("signin.refused", { reason: "device_not_available" }, id);
      } else if (state === "not_saved") say("signin.not_saved", {}, id);
      else if (kind === "personal") grant(id);
      else {
        identity = { device_id: "device", household: true };
        say("signin.granted", granted, id);
      }
    },
    "session.keep_sign_in_again": (_, id) => {
      // The second try is stored.
      if (++trySaving > 1) grant(id);
      else setTimeout(() => say("signin.not_saved", {}, id), 500);
    },
    "session.connect": (_, id) => {
      if (isAway) fail(id);
    },
    "session.retry": () => {
      if (isAway) fail();
    },
    "voice.typed": ({ text }: { text: string }) => {
      answerFakeWords(say, text, nextLine);
      nextLine += 2;
    },
    "device_copy.web_app_listening_read": (_, id) =>
      say("device_copy.web_app_listening", listening, id),
    "device_copy.web_app_listening_choose": (body, id) => {
      listening = body;
      say("device_copy.web_app_listening", listening, id);
    },
    "session.forget_sign_in": (_, id) => say("session.forget_sign_in", {}, id),
    "admin_confirmation.request_code": (_, id) =>
      say("admin_confirmation.code_requested", {}, id),
    "admin_confirmation.check_code": ({ code }: { code: string }, id) => {
      hasConfirmed = code === RIGHT_CODE;
      if (hasConfirmed) {
        say("admin_confirmation.accepted", { valid_for_seconds: 300 }, id);
      } else say("admin_confirmation.refused", { reason: "wrong" }, id);
    },
    "devices.revoke": ({ device }: { device: string }, id) => {
      if (state === "household" && !hasConfirmed) {
        events.onOwnRemoval("confirmation_needed");
        say("admin_confirmation.needed", {}, id);
        return;
      }
      events.onOwnRemoval("removed");
      say("devices.done", { device }, id);
    },
  };
  const failure = isHomeOlder ? "older_server" : "unreachable";
  const fail = (re?: number) =>
    say("session.connect_failed", { reason: "", failure }, re);
  const checkCode = (code: string, id: number) =>
    code === RIGHT_CODE
      ? say("signin.accepted", {}, id)
      : say("signin.refused", { reason: "wrong" }, id);
  const grant = (id: number) => {
    identity = { device_id: "device", person_id: "ada" };
    say("signin.granted", { ...granted, person: "ada" }, id);
    sayFakeHome(say, false);
  };
  const read = (type: string, id: number) => {
    const answer = fakeHomeAnswers[type];
    // Without home only the saved copy answers.
    if (!answer || (isAway && !type.startsWith("device_copy."))) return;
    say(...answer, id);
  };

  if (state === "damaged" || state === "full" || state === "other") {
    queueMicrotask(() => events.onOpenFailed({ reason: state, message: "" }));
  }
  const bridge = createBridge({
    start(give) {
      receive = give;
    },
    post(text) {
      const { type, body, id } = JSON.parse(text) as Envelope;
      if (answers[type]) answers[type](body as never, id);
      else read(type, id);
    },
    close() {
      receive = () => {};
    },
  });
  // As from a worker: once the page listens.
  setTimeout(() => {
    if (isAway) fail();
    else {
      say("session.welcome", {
        version: { major: 1, minor: 0 },
        server_version: "dev",
        household_name: "Casa Voorbeeld",
        ...(isSetUp ? { device: "device" } : {}),
        ...(state === "personal" ? { person: "ada" } : {}),
      });
      if (state === "unfinished") {
        say("setup.needed", { mail_account_set: false });
      }
    }
    if (state === "personal") sayFakeHome(say, isAway);
  });
  return { ...bridge, sound: silentSound };
}
