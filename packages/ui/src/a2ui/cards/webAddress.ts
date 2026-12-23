/**
 * An address a card may open: `http` or `https`, written in full. Anything
 * else, such as `javascript:`, `data:` or a relative address, gives nothing.
 * The server checks an address too, but a bound value can change after that.
 */
export function webAddress(value: unknown): string | undefined {
  if (typeof value !== "string" || !/^https?:\/\//i.test(value.trim())) {
    return undefined;
  }
  try {
    const url = new URL(value.trim());
    return url.protocol === "http:" || url.protocol === "https:"
      ? url.href
      : undefined;
  } catch {
    return undefined;
  }
}

/**
 * An address a card may load a picture, a video or sound from. Names under
 * `localhost` are left out: on some systems the app's own bridge answers there.
 */
export function mediaAddress(value: unknown): string | undefined {
  const address = webAddress(value);
  if (!address) return undefined;
  const host = new URL(address).hostname.replace(/\.$/, "");
  return host === "localhost" || host.endsWith(".localhost")
    ? undefined
    : address;
}
