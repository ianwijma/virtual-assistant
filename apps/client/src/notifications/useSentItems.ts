import type { Bridge, ClipboardSendTargets } from "@heem/bridge";
import { useEffect, useRef } from "react";
import type { SentItemCard } from "./cardShelf";

/**
 * How long the card waits for the name of the device. The server knows it, and
 * a request is never answered when the connection drops.
 */
export const NAME_WAIT_MS = 2000;

/** The name of a device of the person, or undefined when it is not known. */
async function deviceName(
  bridge: Bridge,
  deviceId: string,
): Promise<string | undefined> {
  const answer = await bridge.request("clipboard.send_targets_read", {});
  if (answer.type !== "clipboard.send_targets") return undefined;
  return (answer.body as ClipboardSendTargets).send_targets.find(
    (target) => target.device_id === deviceId,
  )?.device_name;
}

/**
 * Shows a card, with its sound, for each clipboard item another device of the
 * person sends here.
 */
export function useSentItems(
  bridge: Bridge,
  showCard: (card: SentItemCard) => void,
  playSound: () => void,
  enabled = true,
) {
  const show = useRef(showCard);
  show.current = showCard;
  const play = useRef(playSound);
  play.current = playSound;
  useEffect(() => {
    if (!enabled) return;
    return bridge.on("clipboard.device_arrived", (arrived) => {
      const arrivedAt = Date.now();
      Promise.race([
        deviceName(bridge, arrived.from_device_id),
        new Promise<undefined>((resolve) => {
          setTimeout(() => resolve(undefined), NAME_WAIT_MS);
        }),
      ])
        .catch(() => undefined)
        .then((name) => {
          show.current({
            notification_id: `sent-item-${arrived.clipboard_item_id}-${arrivedAt}`,
            sending_device_name: name ?? "Another device",
            arrived_at: arrivedAt,
            needs_answer: false,
            section: "needs_attention",
          });
          play.current();
        });
    });
  }, [bridge, enabled]);
}
