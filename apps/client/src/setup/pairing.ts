import type { Bridge, DeviceKind, Granted } from "@heem/bridge";

/** Ask the server to mail a code. Resolves when it says the code was sent. */
export async function requestCode(bridge: Bridge, email: string) {
  const answer = await bridge.request("signin.email", { email });
  if (answer.type === "signin.refused")
    throw new Error("The email was refused");
}

/** Hand the server the code that was mailed. */
export function sendCode(
  bridge: Bridge,
  entry: { email: string; code: string },
) {
  bridge.send("signin.code", { email: entry.email, code: entry.code });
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
  sendCode(bridge, entry);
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
