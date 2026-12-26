import { useEffect, useState } from "react";
import type { ListeningApi } from "./listening";

export type MicrophoneMute = {
  muted: boolean;
  setMuted: (muted: boolean) => void;
  /**
   * Mutes the open conversation only. Where it is there, the app tells the
   * server and the page does not.
   */
  setConversationMuted?: (muted: boolean) => void;
};

/**
 * The mute of this computer's microphone. Undefined where there is none: no
 * api (a phone, a household device), or an app without a voice.
 */
export function useMicrophoneMute(
  api: ListeningApi | undefined,
): MicrophoneMute | undefined {
  const [muted, setMuted] = useState<boolean>();
  useEffect(() => {
    if (!api) return;
    let current = true;
    let eventSeen = false;
    const stop = api.onStatus(
      (status) => {
        eventSeen = true;
        setMuted(status.muted);
      },
      () => {
        api
          .read()
          .then((status) => current && !eventSeen && setMuted(status.muted))
          .catch(() => {});
      },
    );
    return () => {
      current = false;
      stop();
    };
  }, [api]);
  if (!api || muted === undefined) return undefined;
  const failed = (error: unknown) =>
    console.warn("could not change the mute", error);
  return {
    muted,
    setMuted: (next) => {
      api.setMuted(next).catch(failed);
    },
    setConversationMuted: api.setConversationMuted
      ? (next) => {
          api.setConversationMuted?.(next).catch(failed);
        }
      : undefined,
  };
}
