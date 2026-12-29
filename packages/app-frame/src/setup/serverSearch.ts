/** A home server the device found on the network. */
export type FoundServer = {
  householdName: string;
  address: string;
  /** The fingerprint of the server's key, from its announcement. */
  fingerprint: string;
  /** Whether this app can work with the server's protocol version. */
  protocolCompatible: boolean;
};

/** Whether the server can be chosen: the app works with its protocol version. */
export function canChoose(server: FoundServer): boolean {
  return server.protocolCompatible;
}

/** The first server that can be chosen, if any. */
export function firstChoosable(
  servers: FoundServer[],
): FoundServer | undefined {
  return servers.find(canChoose);
}
