import type { Bridge, Granted } from "@heem/bridge";

/** Ask the server to mail a code. Resolves when it says the code was sent. */
export async function requestCode(bridge: Bridge, email: string) {
  const answer = await bridge.request("signin.email", { email });
  if (answer.type === "signin.refused")
    throw new Error("The email was refused");
}

/** Send the code, register this device and resolve with what the server grants. */
export async function pair(
  bridge: Bridge,
  entry: { email: string; code: string; deviceName: string },
): Promise<Granted> {
  bridge.send("signin.code", { email: entry.email, code: entry.code });
  const answer = await bridge.request("signin.register", {
    kind: "personal",
    name: entry.deviceName,
    capabilities: {
      screen: true,
      character: "live",
      text_input: true,
      microphone: false,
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
  return answer.body as Granted;
}
