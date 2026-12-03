import type { Bridge, DeviceKind, Granted } from "@heem/bridge";

/** Ask the server to mail a code. Resolves when it says the code was sent. */
export async function requestCode(bridge: Bridge, email: string) {
  const answer = await bridge.request("signin.email", { email });
  if (answer.type === "signin.refused")
    throw new Error("The email was refused");
}

function postCode(bridge: Bridge, entry: { email: string; code: string }) {
  return bridge.send("signin.code", { email: entry.email, code: entry.code });
}

/** One line for each reason the server refuses a code. */
const REFUSED_LINES: Record<string, string> = {
  wrong: "That code is wrong.",
  expired: "That code has run out.",
  too_many_tries: "Too many wrong tries. Ask for a new code.",
};

// How long a refusal is waited for.
const REFUSAL_WAIT_MS = 1000;

/**
 * Hand the server the code that was mailed. Resolves when the code is
 * accepted, and rejects with one line about why it was refused.
 *
 * Stop-gap until the protocol answers: the server stays silent on a right
 * code, so the code counts as accepted when no `signin.refused` that answers
 * it arrives within a second.
 */
export function sendCode(
  bridge: Bridge,
  entry: { email: string; code: string },
): Promise<"accepted"> {
  return new Promise((resolve, reject) => {
    let id = -1;
    // Listen before sending, so no answer is missed.
    const stop = bridge.on("signin.refused", (body, envelope) => {
      if (envelope.re !== id) return;
      clearTimeout(timer);
      stop();
      reject(new Error(REFUSED_LINES[body.reason] ?? "That code was refused."));
    });
    const timer = setTimeout(() => {
      stop();
      resolve("accepted");
    }, REFUSAL_WAIT_MS);
    id = postCode(bridge, entry);
  });
}

/** What the server says to a registration: a credential, or a wait for an admin. */
export type Registered =
  | { state: "granted"; granted: Granted }
  | { state: "waiting" };

/** Register this device. A household device may be told to wait for approval. */
export async function register(
  bridge: Bridge,
  entry: {
    kind: DeviceKind;
    deviceName: string;
    room?: string;
    microphone: boolean;
  },
): Promise<Registered> {
  const answer = await bridge.request("signin.register", {
    kind: entry.kind,
    name: entry.deviceName,
    ...(entry.room ? { room: entry.room } : {}),
    capabilities: {
      screen: true,
      character: "live",
      text_input: true,
      microphone: entry.microphone,
      speaker: false,
      wake_word_on_device: false,
      media: false,
      notifications_source: false,
      notifications_actions: false,
      clipboard: false,
      window_control: false,
      start_applications: false,
      always_on: false,
      idle_screen: false,
    },
  });
  if (answer.type === "signin.refused") {
    const reason = (answer.body as { reason?: string }).reason ?? "refused";
    throw new Error(`Pairing was refused: ${reason}`);
  }
  if (answer.type === "signin.waiting") return { state: "waiting" };
  return { state: "granted", granted: answer.body as Granted };
}

/** Send the code, register this device and resolve with what the server grants. */
export async function pair(
  bridge: Bridge,
  entry: {
    email: string;
    code: string;
    deviceName: string;
    kind?: DeviceKind;
    room?: string;
  },
): Promise<Granted> {
  postCode(bridge, entry);
  const registered = await register(bridge, {
    kind: entry.kind ?? "personal",
    deviceName: entry.deviceName,
    room: entry.room,
    microphone: false,
  });
  if (registered.state === "waiting")
    throw new Error("The device waits for approval");
  return registered.granted;
}
