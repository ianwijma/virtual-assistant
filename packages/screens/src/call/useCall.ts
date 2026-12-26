import { useCallback, useRef, useState } from "react";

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
  /** The mute is over without telling the host: the other side was told already. */
  clearMute: () => void;
  /** Drop the call without telling the host: the other side already ended it. */
  reset: () => void;
  toggleChat: () => void;
  setChatShown: (shown: boolean) => void;
};

const idle: CallStatus = { callOn: false, muted: false, chatShown: false };

/** What the host does when the person starts, mutes or ends the call. */
export type CallSends = {
  onStart?: () => void;
  /** The new state: muted or not. */
  onMute?: (muted: boolean) => void;
  onEnd?: () => void;
};

/**
 * The state of a call, kept on the page. With `sends` the host is told when
 * the call starts, is muted or unmuted, and ends (`call.start`, `call.mute`,
 * `call.end`).
 */
export function useCall(sends: CallSends = {}): UseCall {
  const [status, setStatus] = useState<CallStatus>(idle);
  const latest = useRef(status);
  latest.current = status;
  const sendsRef = useRef(sends);
  sendsRef.current = sends;

  const startCall = useCallback(() => {
    if (latest.current.callOn) return;
    const next = { ...idle, callOn: true, startedAt: Date.now() };
    latest.current = next;
    setStatus(next);
    sendsRef.current.onStart?.();
  }, []);
  const endCall = useCallback(() => {
    if (!latest.current.callOn) return;
    latest.current = idle;
    setStatus(idle);
    sendsRef.current.onEnd?.();
  }, []);
  const reset = useCallback(() => {
    latest.current = idle;
    setStatus(idle);
  }, []);
  const toggleMute = useCallback(() => {
    const next = { ...latest.current, muted: !latest.current.muted };
    latest.current = next;
    setStatus(next);
    sendsRef.current.onMute?.(next.muted);
  }, []);
  const clearMute = useCallback(() => {
    if (!latest.current.muted) return;
    const next = { ...latest.current, muted: false };
    latest.current = next;
    setStatus(next);
  }, []);
  const toggleChat = useCallback(() => {
    const next = { ...latest.current, chatShown: !latest.current.chatShown };
    latest.current = next;
    setStatus(next);
  }, []);
  const setChatShown = useCallback((shown: boolean) => {
    const next = { ...latest.current, chatShown: shown };
    latest.current = next;
    setStatus(next);
  }, []);

  return {
    ...status,
    startCall,
    endCall,
    toggleMute,
    clearMute,
    reset,
    toggleChat,
    setChatShown,
  };
}
