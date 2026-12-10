import { useCallback, useState } from "react";

export type CallStatus = {
  callOn: boolean;
  muted: boolean;
  /** The conversation is shown with the call: folded (phone) or the column (stage). */
  chatShown: boolean;
  /** When the call began, in milliseconds. */
  startedAt?: number;
};

export type UseCall = CallStatus & {
  startCall: () => void;
  endCall: () => void;
  toggleMute: () => void;
  toggleChat: () => void;
  setChatShown: (shown: boolean) => void;
};

const idle: CallStatus = { callOn: false, muted: false, chatShown: false };

/**
 * The state of a call, kept on the device. The protocol has no message to
 * start, mute or end a call yet, so these are local.
 */
export function useCall(): UseCall {
  const [status, setStatus] = useState<CallStatus>(idle);

  const startCall = useCallback(
    () =>
      setStatus((current) =>
        current.callOn
          ? current
          : { ...idle, callOn: true, startedAt: Date.now() },
      ),
    [],
  );
  const endCall = useCallback(() => setStatus(idle), []);
  const toggleMute = useCallback(
    () => setStatus((current) => ({ ...current, muted: !current.muted })),
    [],
  );
  const toggleChat = useCallback(
    () =>
      setStatus((current) => ({ ...current, chatShown: !current.chatShown })),
    [],
  );
  const setChatShown = useCallback(
    (shown: boolean) =>
      setStatus((current) => ({ ...current, chatShown: shown })),
    [],
  );

  return {
    ...status,
    startCall,
    endCall,
    toggleMute,
    toggleChat,
    setChatShown,
  };
}
