import type {
  Envelope,
  ExistingDevice,
  Granted,
  Step,
  Transport,
  VoiceState,
  VoiceText,
} from "@heem/bridge";

// The rules are the same as those of `src-tauri/src/fake_core.rs`, and follow
// the real server's session. The right code is the one the reference
// conversation recorded.
const REFERENCE_CODE = "123456";
// The wrong try that is answered with `too_many_tries`, and every one after.
const MOST_WRONG_TRIES = 5;

const FAKE_DEVICES: ExistingDevice[] = [
  {
    device: "iphone",
    device_name: "iPhone",
    room_name: "Living room",
    form: "phone",
    registered_at: Date.UTC(2026, 11, 12),
    connected: true,
  },
  {
    device: "old-desk",
    device_name: "Desk",
    room_name: "Study",
    form: "desktop",
    registered_at: Date.UTC(2026, 10, 3),
    connected: false,
  },
];

type ReplyStep =
  | { type: "voice.state"; body: VoiceState }
  | { type: "voice.text"; body: VoiceText };

type Attempt = { wrongTries: number; confirmed: boolean };

/**
 * A transport whose far side is a fake core that answers by rules. It takes
 * only the credential and the assistant's first reply from `steps`.
 */
export function createFakeCoreTransport(steps: Step[]): Transport {
  let granted: Granted | undefined;
  const reply: ReplyStep[] = [];
  let afterTyped = false;
  for (const step of steps) {
    if (step.step === "device" && step.envelope.type === "voice.typed") {
      afterTyped = true;
    }
    if (step.step !== "server") continue;
    const { type, body } = step.envelope;
    if (type === "signin.granted") granted ??= body as Granted;
    else if (afterTyped && type === "voice.state") {
      reply.push({ type, body: body as VoiceState });
    } else if (afterTyped && type === "voice.text") {
      const text = body as VoiceText;
      if (text.from === "assistant") reply.push({ type, body: text });
    }
  }
  if (!granted) throw new Error("the reference conversation has no credential");
  const credential = granted;

  const attempts = new Map<string, Attempt>();
  let lastLine = 0;
  let replied = false;
  let lastId = 0;
  let receive: ((text: string) => void) | undefined;

  const send = (type: string, body: unknown, re?: number) => {
    lastId += 1;
    const envelope: Envelope = { type, id: lastId, body } as Envelope;
    if (re !== undefined) envelope.re = re;
    const text = JSON.stringify(envelope);
    queueMicrotask(() => receive?.(text));
  };

  const typed = (text: string) => {
    lastLine += 1;
    send("voice.text", {
      line: lastLine,
      from: "typed",
      append: text,
      done: true,
    });
    if (!replied) {
      replied = true;
      // Recorded assistant line number -> the live one.
      const lines = new Map<number, number>();
      for (const step of reply) {
        if (step.type === "voice.state") {
          send(step.type, step.body);
          continue;
        }
        let line = lines.get(step.body.line);
        if (line === undefined) {
          lastLine += 1;
          line = lastLine;
          lines.set(step.body.line, line);
        }
        send(step.type, { ...step.body, line });
      }
      return;
    }
    for (const state of ["thinking", "idle"]) {
      send("voice.state", {
        state,
        muted: false,
        notification_arrived: false,
      });
    }
  };

  const handle = (sent: Envelope) => {
    const body = sent.body as Record<string, unknown>;
    switch (sent.type) {
      case "session.connect":
        send(
          "session.welcome",
          {
            version: { major: 1, minor: 0 },
            server_version: "0.1.0",
            household_name: "Home",
          },
          sent.id,
        );
        break;
      case "signin.email":
        // A new email attempt clears any earlier confirmation, as the real server does.
        attempts.clear();
        attempts.set(String(body.email), { wrongTries: 0, confirmed: false });
        send("signin.code_sent", {}, sent.id);
        break;
      case "signin.code": {
        const email = String(body.email);
        const attempt = attempts.get(email) ?? {
          wrongTries: 0,
          confirmed: false,
        };
        attempts.set(email, attempt);
        // Locked until a new code is asked for by email.
        if (
          body.code === REFERENCE_CODE &&
          attempt.wrongTries < MOST_WRONG_TRIES
        ) {
          attempt.confirmed = true;
          send("signin.accepted", {}, sent.id);
          break;
        }
        attempt.wrongTries += 1;
        send(
          "signin.refused",
          {
            reason:
              attempt.wrongTries >= MOST_WRONG_TRIES
                ? "too_many_tries"
                : "wrong",
          },
          sent.id,
        );
        break;
      }
      case "signin.ask_to_join":
        // The fake has no admin, so a household device stays waiting.
        send(
          "signin.waiting",
          { waiting_token: "token", match_number: 42 },
          sent.id,
        );
        break;
      case "signin.withdraw":
        send("signin.withdrawn", {}, sent.id);
        break;
      case "signin.devices_list":
        // The stand-in devices, for development builds only.
        if (import.meta.env.DEV) {
          send("signin.devices", { devices: FAKE_DEVICES }, sent.id);
        }
        break;
      case "signin.register": {
        const confirmed = [...attempts.values()].some((a) => a.confirmed);
        if (body.kind === "household")
          send("signin.refused", { reason: "not_approved" }, sent.id);
        else if (!confirmed)
          send("signin.refused", { reason: "wrong" }, sent.id);
        else {
          send("signin.granted", credential, sent.id);
          // The real server names the device's assistants right after the grant.
          send("assistants.assigned", {
            assistants: [
              { assistant: "assistant-1", name: "Heem", wake_phrases: [] },
            ],
          });
        }
        break;
      }
      case "rooms.list":
        // The stand-in room list, for development builds only.
        if (import.meta.env.DEV) {
          send(
            "rooms.listed",
            {
              rooms: [
                { room: "living-room", room_name: "Living room" },
                { room: "kitchen", room_name: "Kitchen" },
                { room: "study", room_name: "Study" },
              ],
            },
            sent.id,
          );
        }
        break;
      case "voice.typed":
        typed(String(body.text));
        break;
    }
  };

  return {
    start(r) {
      receive = r;
    },
    post(text) {
      handle(JSON.parse(text) as Envelope);
    },
    close() {
      receive = undefined;
    },
  };
}
