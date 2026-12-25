import type { Bridge, ClipboardSendTargets } from "@heem/bridge";
import { useCallback, useEffect, useRef } from "react";
import type { SentItemCard } from "./cardShelf";
import { useSignInEnded } from "./useSignInEnded";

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
  // Goes up when the sign-in ends: an item that still waits for its name then
  // was sent to somebody who is no longer here.
  const signIns = useRef(0);
  const ended = useCallback(() => {
    signIns.current += 1;
  }, []);
  useSignInEnded(bridge, ended, enabled);
  useEffect(() => {
    if (!enabled) return;
    return bridge.on("clipboard.device_arrived", (arrived) => {
      const arrivedAt = Date.now();
      const signIn = signIns.current;
      Promise.race([
        deviceName(bridge, arrived.from_device_id),
        new Promise<undefined>((resolve) => {
          setTimeout(() => resolve(undefined), NAME_WAIT_MS);
        }),
      ])
        .catch(() => undefined)
        .then((name) => {
          if (signIns.current !== signIn) return;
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
