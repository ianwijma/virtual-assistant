import type {
  AskToJoin,
  Bridge,
  Capabilities,
  DeviceId,
  DeviceKind,
  Granted,
  Refused,
  RefusedReason,
  Register,
  WaitingForApproval,
} from "@heem/bridge";
import type { AppPlatform } from "../platform/platform";
import { SetupProblem } from "./ownServer";

type RegisteringDevice = Pick<
  AppPlatform,
  "capabilities" | "registrationForm" | "browserKey"
>;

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
 * Hand the server an invite code, for a household device. It counts on this
 * connection only. Rejects with one line about why it was refused.
 */
export async function sendInvite(bridge: Bridge, code: string) {
  const answer = await bridge.request("signin.invite", { code });
  if (answer.type === "signin.accepted") return;
  const reason = (answer.body as { reason?: string }).reason ?? "";
  throw new SetupProblem(REFUSED_LINES[reason] ?? "That code was refused.");
}

/** Why the chosen device was not taken over. The person chooses or confirms. */
type ChoiceRefused = Extract<
  RefusedReason,
  "device_not_available" | "device_is_online"
>;

/**
 * Whether a refusal is only about the chosen device. The pane with the name
 * tells it, and the sign-in or the approval still counts.
 */
export function isAboutChosenDevice(
  reason: RefusedReason,
): reason is ChoiceRefused {
  return reason === "device_not_available" || reason === "device_is_online";
}

/**
 * What the server says to a registration: a credential, or that the chosen
 * device cannot be taken over any more, or only once the person confirms it as
 * it is online. `not_saved`: a credential that the browser did not store.
 */
export type Registered =
  | { state: "granted"; granted: Granted }
  | { state: ChoiceRefused }
  | { state: "not_saved" };

type Registration = {
  kind: DeviceKind;
  deviceName: string;
  /** Left out, the device is in no room, also one whose place it takes. */
  room?: string;
  /** Of the approved request of a household device. */
  waitingToken?: string;
  /** The device whose place this one takes. */
  existingDevice?: DeviceId;
  /** The person said that it may be taken also while it is online. */
  confirmsOnlineDevice?: boolean;
};

/**
 * What this device can do, as it states itself. A household device shows the
 * idle screen and the glance bars, and no assistant acts on its windows or opens
 * personal settings: each declares what a household tablet does (decision 2182).
 * The app states this itself only once it is signed in as one.
 */
async function capabilitiesAs(
  kind: DeviceKind,
  device: RegisteringDevice,
): Promise<Capabilities> {
  const capabilities = await device.capabilities();
  if (kind === "personal") return capabilities;
  return {
    ...capabilities,
    always_on: true,
    idle_screen: true,
    window_control: false,
    open_settings: false,
  };
}

/**
 * How a household device announces itself. With the token of its request it
 * comes back to that one.
 */
export async function announcementOf(
  device: RegisteringDevice,
  waitingToken?: string,
): Promise<AskToJoin> {
  return {
    form: device.registrationForm(),
    capabilities: await capabilitiesAs("household", device),
    ...(waitingToken ? { waiting_token: waitingToken } : {}),
  };
}

/** A household device asks to join. Gives its request, which an admin approves. */
export async function askToJoin(
  bridge: Bridge,
  device: RegisteringDevice,
): Promise<WaitingForApproval> {
  const answer = await bridge.request(
    "signin.ask_to_join",
    await announcementOf(device),
  );
  if (answer.type === "signin.waiting")
    return answer.body as WaitingForApproval;
  throw new SetupProblem("The server did not take the request. Try again.");
}

/** What this device registers with. */
async function registrationOf(
  device: RegisteringDevice,
  entry: Registration,
): Promise<Register> {
  const browser_key = device.browserKey?.();
  return {
    kind: entry.kind,
    form: device.registrationForm(),
    name: entry.deviceName,
    ...(entry.room ? { room: entry.room } : {}),
    ...(entry.waitingToken ? { waiting_token: entry.waitingToken } : {}),
    ...(entry.existingDevice ? { existing_device: entry.existingDevice } : {}),
    ...(entry.confirmsOnlineDevice ? { confirms_online_device: true } : {}),
    ...(browser_key ? { browser_key } : {}),
    capabilities: await capabilitiesAs(entry.kind, device),
  };
}

/** Register this device. A household device has been approved before. */
export async function register(
  bridge: Bridge,
  device: RegisteringDevice,
  entry: Registration,
): Promise<Registered> {
  const answer = await bridge.request(
    "signin.register",
    await registrationOf(device, entry),
  );
  if (answer.type === "signin.refused") {
    const { reason } = answer.body as Refused;
    if (isAboutChosenDevice(reason)) return { state: reason };
    throw new Error(`Pairing was refused: ${reason}`);
  }
  if (answer.type === "signin.not_saved") return { state: "not_saved" };
  return { state: "granted", granted: answer.body as Granted };
}

/** Send the code, register this device and resolve with what the server grants. */
export async function pair(
  bridge: Bridge,
  device: RegisteringDevice,
  entry: {
    email: string;
    code: string;
    deviceName: string;
    kind?: DeviceKind;
    room?: string;
  },
): Promise<Granted> {
  postCode(bridge, entry);
  const registered = await register(bridge, device, {
    kind: entry.kind ?? "personal",
    deviceName: entry.deviceName,
    room: entry.room,
  });
  if (registered.state !== "granted")
    throw new Error(`The device is not signed in: ${registered.state}`);
  return registered.granted;
}
