/** A home server the device found on the network. */
export type FoundServer = {
  householdName: string;
  address: string;
  /** The fingerprint of the server's key, when the finder knows it. */
  fingerprint?: string;
};

/**
 * FAKE until the mDNS port exists: it waits a moment, then finds one server.
 * "Home" is the household name in the reference `session.welcome`.
 */
export async function findServers(): Promise<FoundServer[]> {
  await new Promise((resolve) => setTimeout(resolve, 600));
  return [{ householdName: "Home", address: "heem.local" }];
}
