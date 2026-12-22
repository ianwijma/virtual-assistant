import type { Envelope, ModelState, Transport } from "@heem/bridge";

// The code the fake server accepts.
const RIGHT_CODE = "123456";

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

/**
 * A transport whose far side is a fake server that answers by rules, like the
 * first-run set-up of the real one. On start it sends what a fresh connection
 * gets: `session.welcome`, then `setup.needed`.
 */
export function createFakeServerTransport(): Transport {
  let lastId = 0;
  let receive: ((text: string) => void) | undefined;

  const send = (type: string, body: unknown, re?: number) => {
    lastId += 1;
    const envelope: Envelope = { type, id: lastId, body };
    if (re !== undefined) envelope.re = re;
    const text = JSON.stringify(envelope);
    queueMicrotask(() => receive?.(text));
  };

  const handle = (sent: Envelope) => {
    const body = sent.body as Record<string, unknown>;
    switch (sent.type) {
      case "health.ping":
        send("health.pong", {}, sent.id);
        break;
      case "setup.mail_account":
        if (String(body.host ?? "").trim() === "") {
          send("setup.refused", { reason: "mail_failed" }, sent.id);
        } else send("setup.saved", {}, sent.id);
        break;
      case "signin.email":
        send("signin.code_sent", {}, sent.id);
        break;
      case "signin.code":
        if (body.code === RIGHT_CODE) send("signin.accepted", {}, sent.id);
        else send("signin.refused", { reason: "wrong" }, sent.id);
        break;
      case "signin.register":
        // The first person of a set-up is the admin.
        send(
          "signin.granted",
          {
            credential: "mock-credential",
            device: "mock-device",
            person: "mock-person",
            role: "admin",
          },
          sent.id,
        );
        break;
      case "setup.household":
      case "setup.speech":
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
      send("session.welcome", {
        version: { major: 0, minor: 1 },
        server_version: "0.0.0-mock",
        // Until the household is named, the server calls it "Heem".
        household_name: "Heem",
      });
      send("setup.needed", { mail_account_set: false });
    },
    post(text) {
      handle(JSON.parse(text) as Envelope);
    },
    close() {
      receive = undefined;
    },
  };
}
