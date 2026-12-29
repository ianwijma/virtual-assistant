import type {
  Bridge,
  DeviceKind,
  Granted,
  Register,
  WaitingForApproval,
} from "@heem/bridge";
import type { AppPlatform } from "../platform/platform";
import { SetupProblem } from "./ownServer";

type RegisteringDevice = Pick<AppPlatform, "capabilities" | "registrationForm">;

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

/**
 * What the server says to a registration: a credential, or a wait for an admin.
 * `not_saved`: a credential that the browser did not store.
 */
export type Registered =
  | { state: "granted"; granted: Granted }
  | { state: "waiting"; waitingToken: string }
  | { state: "not_saved" };

type Registration = {
  kind: DeviceKind;
  deviceName: string;
  room?: string;
  /** Of the request that a household device takes over again. */
  waitingToken?: string;
};

/**
 * What this device registers with. The form and the capabilities are what the
 * device states itself: only what differs on a household device is set here.
 */
export async function registrationOf(
  device: RegisteringDevice,
  entry: Registration,
): Promise<Register> {
  const capabilities = await device.capabilities();
  const form = device.registrationForm();
  // Every household device declares what a household tablet does (decision
  // 2182).
  const onTheWall = entry.kind === "household";
  return {
    kind: entry.kind,
    form,
    name: entry.deviceName,
    ...(entry.room ? { room: entry.room } : {}),
    ...(entry.waitingToken ? { waiting_token: entry.waitingToken } : {}),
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
  };
}

/** Register this device. A household device may be told to wait for approval. */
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
    const reason = (answer.body as { reason?: string }).reason ?? "refused";
    throw new Error(`Pairing was refused: ${reason}`);
  }
  if (answer.type === "signin.waiting") {
    const { waiting_token } = answer.body as WaitingForApproval;
    return { state: "waiting", waitingToken: waiting_token };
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
  if (registered.state === "waiting")
    throw new Error("The device waits for approval");
  if (registered.state === "not_saved")
    throw new Error("The sign-in was not stored");
  return registered.granted;
}
