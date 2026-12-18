import type { Bridge, DeviceKind, Granted } from "@heem/bridge";
import { invoke } from "@tauri-apps/api/core";
import { deviceForm } from "./device-form";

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

/**
 * Hand the server the code that was mailed. Resolves on `signin.accepted`,
 * and rejects with one line about why it was refused (`signin.refused`).
 */
export async function sendCode(
  bridge: Bridge,
  entry: { email: string; code: string },
): Promise<"accepted"> {
  const answer = await bridge.request("signin.code", {
    email: entry.email,
    code: entry.code,
  });
  if (answer.type === "signin.accepted") return "accepted";
  const reason = (answer.body as { reason?: string }).reason ?? "";
  throw new Error(REFUSED_LINES[reason] ?? "That code was refused.");
}

/**
 * What the desktop app can do with windows, asked of the app itself so the
 * registration says what the app later announces. Outside the app, or on a
 * device that has no such command, it can do neither.
 */
async function windowCapabilities(): Promise<{
  window_control: boolean;
  open_settings: boolean;
}> {
  try {
    return await invoke("window_capabilities");
  } catch {
    return { window_control: false, open_settings: false };
  }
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
  },
): Promise<Registered> {
  const windows = await windowCapabilities();
  const form = deviceForm();
  const onTheWall = entry.kind === "household" && form === "tablet";
  const answer = await bridge.request("signin.register", {
    kind: entry.kind,
    form,
    name: entry.deviceName,
    ...(entry.room ? { room: entry.room } : {}),
    capabilities: {
      screen: true,
      character: "live",
      text_input: true,
      // Found later, when a person starts talking.
      microphone: false,
      speaker: false,
      wake_word_on_device: false,
      media: false,
      notifications_source: false,
      notifications_actions: false,
      clipboard: false,
      ...windows,
      start_applications: false,
      // The tablet on the wall shows the idle screen and the glance bars.
      always_on: onTheWall,
      idle_screen: onTheWall,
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
  });
  if (registered.state === "waiting")
    throw new Error("The device waits for approval");
  return registered.granted;
}
