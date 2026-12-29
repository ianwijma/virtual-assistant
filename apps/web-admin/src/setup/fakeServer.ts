import type { Envelope, ModelState, Transport } from "@heem/bridge";

// The code the fake server accepts.
const RIGHT_CODE = "123456";

// The first person of a set-up is the admin.
const SIGNED_IN_AS = {
  device: "mock-device",
  person: "mock-person",
  role: "admin",
} as const;

const MOCK_MODELS: ModelState[] = [
  {
    model_key: "moonshine-tiny-en-int8",
    model_kind: "speech_to_text",
    display_name: "Moonshine tiny, English",
    publisher_name: "Useful Sensors",
    publisher_link: "https://github.com/usefulsensors/moonshine",
    licence_name: "MIT",
    byte_count: 107_600_538,
    stage: { type: "installed" },
  },
  {
    model_key: "piper-en-us-ljspeech-medium",
    model_kind: "voice",
    display_name: "Piper voice ljspeech (medium)",
    publisher_name: "Bryce Beattie",
    publisher_link: "https://brycebeattie.com/files/tts/",
    licence_name: "public-domain",
    byte_count: 63_536_351,
    stage: { type: "installed" },
  },
];

/** What the fake core and server remember over a reload of the tab. */
type FakeTab = {
  signedIn?: boolean;
  mailSet?: boolean;
  setUp?: boolean;
  location?: string;
};

const TAB_KEY = "heem.fake-tab";

/** How the dev server's page is told to lose its connection and to find it again. */
export type FakeConnection = { drop(): void; restore(): void };

/**
 * A transport whose far side is a fake server that answers by rules, like the
 * first-run set-up of the real one. On start it sends what a fresh connection
 * gets: `session.welcome`, then `setup.needed`. With `keepTab` it remembers the
 * sign-in and the page location over a reload, as the core in the browser does,
 * and puts a `FakeConnection` on the page as `heemFakeConnection`.
 */
export function createFakeServerTransport(
  options: { keepTab?: boolean } = {},
): Transport {
  let lastId = 0;
  let receive: ((text: string) => void) | undefined;
  let connected = true;
  const tab: FakeTab = options.keepTab
    ? JSON.parse(sessionStorage.getItem(TAB_KEY) ?? "{}")
    : {};
  const remember = (change: FakeTab) => {
    Object.assign(tab, change);
    if (options.keepTab) sessionStorage.setItem(TAB_KEY, JSON.stringify(tab));
  };

  const setupNeeded = () => ({
    mail_account_set: tab.mailSet ?? false,
    suggested_household_address: "192.168.1.20",
  });

  const connect = () => {
    if (!connected) {
      send("session.connect_failed", { reason: "the fake server is away" });
      return;
    }
    send("session.welcome", {
      version: { major: 0, minor: 1 },
      server_version: "0.0.0-mock",
      // Until the household is named, the server calls it "Heem".
      household_name: "Heem",
      ...(tab.signedIn ? SIGNED_IN_AS : {}),
    });
    if (tab.setUp) return;
    send("setup.needed", setupNeeded());
  };

  const send = (type: string, body: unknown, re?: number) => {
    lastId += 1;
    const envelope: Envelope = { type, id: lastId, body };
    if (re !== undefined) envelope.re = re;
    const text = JSON.stringify(envelope);
    queueMicrotask(() => receive?.(text));
  };

  const handle = (sent: Envelope) => {
    const body = sent.body as Record<string, unknown>;
    // These two are for the page's own core, connection or not.
    if (sent.type === "session.page_location") {
      remember({ location: String(body.location) });
      return;
    }
    if (sent.type === "session.connect") {
      connect();
      return;
    }
    if (!connected) return;
    switch (sent.type) {
      case "health.ping":
        send("health.pong", {}, sent.id);
        break;
      case "setup.mail_account":
        if (String(body.host ?? "").trim() === "") {
          send("setup.refused", { reason: "mail_failed" }, sent.id);
        } else {
          remember({ mailSet: true });
          send("setup.saved", {}, sent.id);
        }
        break;
      case "signin.email":
        send("signin.code_sent", {}, sent.id);
        break;
      case "signin.code":
        if (body.code === RIGHT_CODE) send("signin.accepted", {}, sent.id);
        else send("signin.refused", { reason: "wrong" }, sent.id);
        break;
      case "signin.register":
        remember({ signedIn: true });
        send(
          "signin.granted",
          { credential: "mock-credential", ...SIGNED_IN_AS },
          sent.id,
        );
        if (!tab.setUp) {
          send("setup.needed", setupNeeded());
        }
        break;
      case "setup.household": {
        // A scheme or a path is no address; a name under `.example` stands for
        // one that leads elsewhere.
        const address = String(body.household_address ?? "");
        const reason = address.includes("/")
          ? "household_address_not_valid"
          : address.endsWith(".example") && !body.household_address_confirmed
            ? "household_address_elsewhere"
            : undefined;
        if (reason) send("setup.refused", { reason }, sent.id);
        else send("setup.saved", {}, sent.id);
        break;
      }
      case "setup.speech":
        // The last step.
        remember({ setUp: true });
        send("setup.saved", {}, sent.id);
        break;
      case "models.list":
      case "models.download":
        // The mock has nothing to download: every model is in place.
        send("models.states", { models: MOCK_MODELS }, sent.id);
        break;
    }
  };

  return {
    start(onReceive) {
      receive = onReceive;
      if (tab.location !== undefined) {
        send("session.page_location", { location: tab.location });
      }
      connect();
      if (!options.keepTab) return;
      const fakeConnection: FakeConnection = {
        drop() {
          connected = false;
          send("session.connect_failed", { reason: "the fake server is away" });
        },
        restore() {
          connected = true;
          // The core finds a server that signed it in again by itself.
          if (tab.signedIn) setTimeout(connect, 1000);
        },
      };
      Object.assign(globalThis, { heemFakeConnection: fakeConnection });
    },
    post(text) {
      handle(JSON.parse(text) as Envelope);
    },
    close() {
      receive = undefined;
    },
  };
}
