import type { ConnectFailure, Side } from "@heem/bridge";

/** What the field takes, under it. */
export const ADDRESS_HINT = "A name or an IP address, such as 192.168.1.20";

const NOT_AN_ADDRESS =
  "This is not a server address. Type a name or an IP address, such as 192.168.1.20.";

/** Why the server step stays open, in words for a person. */
export const CONNECT_PROBLEMS: Record<ConnectFailure | "lost", string> = {
  address_invalid: NOT_AN_ADDRESS,
  unreachable:
    "Nothing answers at this address. Is the server on, and is this device on the same network?",
  not_heem: "Something answers at this address, but it is not a Heem server.",
  other_server: "Another server answers at this address than the one expected.",
  older_server: "This server is older than this app. Update the server first.",
  lost: "The connection to the server was lost. Try again.",
};

/** What to update when the app and the server cannot work together. */
export const UPDATE_PROBLEMS: Record<Side, string> = {
  app: "This app is too old for this server. Update the app first.",
  server: "This server is too old for this app. Update the server first.",
};

const PORT = /^\d{1,5}$/;
const NAME =
  /^[a-z0-9]([a-z0-9-]*[a-z0-9])?(\.[a-z0-9]([a-z0-9-]*[a-z0-9])?)*$/;
// Loose: the connection says whether it is a real one. `%2` names an interface.
const IPV6 = /^[0-9a-f:.]*:[0-9a-f:.]*(%[a-z0-9]+)?$/;

/**
 * The address a person typed or pasted, as `session.connect` takes it: a host,
 * with its port when it is not 443. What a pasted web address has around it
 * (`https://`, a path) is left out. Undefined when it is no address.
 */
export function readServerAddress(typed: string): string | undefined {
  const address = typed
    .trim()
    .toLowerCase()
    .replace(/^(https?|wss?):\/\//, "")
    .replace(/[/?#].*$/, "");
  // A plain IPv6 address has colons of its own, so no port.
  if (IPV6.test(address) && address.split(":").length > 2)
    return `[${address}]`;
  const [, host = "", port] =
    /^(\[[^\]]*\]|[^:]*)(?::(.*))?$/.exec(address) ?? [];
  const inBrackets = host.startsWith("[") && IPV6.test(host.slice(1, -1));
  // A name ends in a dot when it is written in full.
  const name = host.replace(/\.$/, "");
  if (!inBrackets && !NAME.test(name)) return undefined;
  // Digits and dots only: an IPv4 address, in four parts.
  if (/^[\d.]+$/.test(name) && !isIpv4(name)) return undefined;
  if (port === undefined) return name;
  if (!PORT.test(port) || Number(port) < 1 || Number(port) > 65535)
    return undefined;
  return Number(port) === 443 ? name : `${name}:${Number(port)}`;
}

function isIpv4(text: string) {
  const parts = text.split(".");
  return (
    parts.length === 4 &&
    parts.every((part) => /^\d{1,3}$/.test(part) && Number(part) <= 255)
  );
}
