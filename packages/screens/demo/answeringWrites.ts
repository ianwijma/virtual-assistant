import type { Bridge } from "@heem/bridge";

/**
 * A fake bridge that also answers a write that is asked for, as the forms do:
 * it is done as one that is sent. With `?refuse=1` every write is refused.
 */
export function answeringWrites(bridge: Bridge): Bridge {
  const refuses = new URLSearchParams(location.search).has("refuse");
  const request = async (type: string, body: unknown) => {
    const kind = /^device_copy\.(list|timer)_/.exec(type)?.[1];
    if (!kind) return bridge.request(type as never, body as never);
    if (!refuses) bridge.send(type as never, body as never);
    return {
      type: `device_copy.${kind}_saved`,
      id: 1,
      body: { saved: !refuses, [`${kind}_id`]: "saved", item_id: "saved" },
    };
  };
  return { ...bridge, request } as unknown as Bridge;
}
