import type { Bridge, Capabilities, DeviceKind, Granted } from "@heem/bridge";
import { invoke } from "@tauri-apps/api/core";
import { deviceForm } from "./device-form";

/** Ask the server to mail a code. Resolves when it says the code was sent. */
export async function requestCode(bridge: Bridge, email: string) {
  const answer = await bridge.request("signin.email", { email });
  if (answer.type === "signin.refused") {
    const { reason } = answer.body as { reason?: string };
    throw new Error(
      reason === "too_many_tries"
        ? "Too many codes were asked for. Try again later."
        : "The email was refused",
    );
  }
}

function postCode(bridge: Bridge, entry: { email: string; code: string }) {
  return bridge.send("signin.code", { email: entry.email, code: entry.code });
}

/** One line for each reason the server refuses a code. */
const REFUSED_LINES: Record<string, string> = {
  wrong: "That code is wrong.",
  expired: "That code has run out.",
  too_many_tries:
    "Too many wrong tries. Wait 10 minutes, then ask for a new code.",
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
 * What this device can do, asked of the app itself: the registration states
 * exactly what the app states when it connects. Nothing is added here, so the
 * two cannot drift apart (`register` sets what differs on a household
 * device). Outside the app a page has a screen and typing.
 */
async function deviceCapabilities(): Promise<Capabilities> {
  try {
    return await invoke<Capabilities>("device_capabilities");
  } catch {
    return { screen: true, text_input: true };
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
  const capabilities = await deviceCapabilities();
  const form = deviceForm();
  // Every household device declares what a household tablet does (decision
  // 2182).
  const onTheWall = entry.kind === "household";
  const answer = await bridge.request("signin.register", {
    kind: entry.kind,
    form,
    name: entry.deviceName,
    ...(entry.room ? { room: entry.room } : {}),
    // A household device shows the idle screen and the glance bars, and no
    // assistant acts on its windows or opens personal settings. The app states
    // this itself only once it is signed in as a household device.
    capabilities: onTheWall
      ? {
          ...capabilities,
          always_on: true,
          idle_screen: true,
          window_control: false,
          open_settings: false,
        }
      : capabilities,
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
