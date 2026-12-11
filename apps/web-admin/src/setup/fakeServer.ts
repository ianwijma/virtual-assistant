import type { Envelope, Transport } from "@heem/bridge";

// The code the fake server accepts.
const RIGHT_CODE = "123456";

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
