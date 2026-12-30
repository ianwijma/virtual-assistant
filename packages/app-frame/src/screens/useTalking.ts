import type { Bridge, DeviceState } from "@heem/bridge";
import { useCall } from "@heem/screens";
import { useEffect, useRef, useState } from "react";
import type { MicrophoneMute } from "../settings/useMicrophoneMute";
import type { ShownAssistant } from "./useShownAssistant";

/** The states in which the server takes what is said for the assistant. */
const hearing: ReadonlySet<DeviceState> = new Set([
  "listening",
  "follow_up",
  "refusing",
]);

/** The window that owns the conversation, on a person's computer. */
export type ConversationOwner = {
  /** A push-to-talk key is held, or the toggle is on. */
  talkKeyOn: boolean;
  /**
   * Ends whatever is open: the talk key and the toggle let go, and the server
   * is told. It is over once this resolves.
   */
  end: () => Promise<void>;
};

/**
 * The spoken conversation of a page: the call a button of this page started,
 * or one it did not start (the wake phrase, the push-to-talk key). The server
 * takes the same messages for Mute and End of both.
 */
export function useTalking(
  bridge: Bridge,
  {
    shown,
    signedIn,
    conversationOpen = false,
    microphoneMute,
    owner,
  }: {
    /** The assistant the device shows: a call is started with that one. */
    shown: ShownAssistant;
    signedIn: boolean;
    /** A conversation is open that this page did not start. */
    conversationOpen?: boolean;
    microphoneMute?: MicrophoneMute;
    /**
     * This page owns the conversation: it is on from the moment the server or
     * this computer listens, before any words are recognised. Without it, from
     * the first words that are heard.
     */
    owner?: ConversationOwner;
  },
) {
  // A call keeps its assistant until it ends, also when that one is taken off
  // the device meanwhile.
  const [callAssistant, setCallAssistant] = useState<ShownAssistant>();
  const { assistantId = "", name: assistantName = "Assistant" } =
    callAssistant ?? shown;
  // The id of the last `call.start`: a refusal of it, or the `voice.closed`
  // that ends its call, answers it.
  const startId = useRef<number | undefined>(undefined);
  const [callStart, setCallStart] = useState<number>();
  // The assistant of a call whose connection dropped, until a call starts.
  const [lostCall, setLostCall] = useState<ShownAssistant>();
  // The same, while home has not refused the call that came after it.
  const lostBefore = useRef<ShownAssistant>(undefined);
  /** The assistant of the call that starts. */
  const startWith = useRef("");
  // The mute of a conversation this page did not start. Each begins unmuted.
  const [turnMuted, setTurnMuted] = useState(false);
  const call = useCall({
    onStart: () => {
      lostBefore.current = lostCall;
      setLostCall(undefined);
      // The call begins unmuted, and so does what goes on when it is refused.
      if (turnMuted) {
        setTurnMuted(false);
        bridge.send("call.mute", { muted: false });
      }
      startId.current = bridge.send("call.start", {
        assistant: startWith.current,
      });
      setCallStart(startId.current);
    },
    onMute: (muted) => bridge.send("call.mute", { muted }),
    onEnd: () => bridge.send("call.end", {}),
  });
  const resetCall = call.reset;
  // For the listeners below: the call that a drop would take with it.
  const onCall = useRef<ShownAssistant>(undefined);
  onCall.current = call.callOn
    ? { assistantId, name: assistantName }
    : undefined;
  useEffect(() => {
    if (!call.callOn) setCallAssistant(undefined);
  }, [call.callOn]);
  // Words were spoken, and the conversation has not closed since: by the wake
  // phrase or the key, also where it does not open the stage.
  const [spokenOpen, setSpokenOpen] = useState(false);
  // The server listened for the assistant and is not done with it, whether
  // words came or not.
  const [serverHears, setServerHears] = useState(false);
  useEffect(() => {
    if (conversationOpen) setTurnMuted(false);
  }, [conversationOpen]);

  const microphoneMuted = microphoneMute?.muted === true;
  // On a desktop with a microphone the app is the only one that tells the
  // server of a mute, so an older one never comes after a newer one. This page
  // asks the app, and shows what the server says.
  const muteConversation = microphoneMute?.setConversationMuted;
  const [mutedOnServer, setMutedOnServer] = useState(false);
  useEffect(() => {
    const over = () => {
      setMutedOnServer(false);
      setServerHears(false);
    };
    const stops = [
      bridge.on("voice.state", (state) => {
        setMutedOnServer(state.muted === true);
        // It thinks and speaks about what it heard, until it is idle. A typed
        // question makes it do so too, without having listened.
        setServerHears(
          (before) =>
            hearing.has(state.state) || (before && state.state !== "idle"),
        );
      }),
      // The conversation is gone with its session.
      bridge.on("session.connect_failed", over),
      bridge.on("session.welcome", over),
    ];
    return () => {
      for (const stop of stops) stop();
    };
  }, [bridge]);
  const mutedHere = call.callOn ? call.muted : turnMuted;
  const muted =
    microphoneMuted || (muteConversation ? mutedOnServer : mutedHere);
  const toggleMute = () => {
    // Muted by the key, the tray or the launcher: that mute goes.
    if (microphoneMuted) {
      microphoneMute?.setMuted(false);
      return;
    }
    if (muteConversation) {
      muteConversation(!mutedOnServer);
      return;
    }
    if (call.callOn) {
      call.toggleMute();
      return;
    }
    setTurnMuted(!turnMuted);
    bridge.send("call.mute", { muted: !turnMuted });
  };
  const endOwned = owner?.end;
  /** Ends the conversation. It is over once this resolves. */
  const end = async () => {
    if (endOwned) {
      await endOwned();
      resetCall();
    } else if (call.callOn) call.endCall();
    else bridge.send("call.end", {});
    setSpokenOpen(false);
    setServerHears(false);
    setTurnMuted(false);
  };
  // The server refused the start, or the call is gone with the session: drop
  // the local call too.
  useEffect(() => {
    const ofThisCall = (re: number | undefined) =>
      re !== undefined && re === startId.current;
    const loseCall = () => {
      if (onCall.current) setLostCall(onCall.current);
      resetCall();
      setSpokenOpen(false);
      // Home knows of no mute on the next connection.
      setTurnMuted(false);
    };
    const stops = [
      bridge.on("permission.denied", (_, envelope) => {
        if (!ofThisCall(envelope.re)) return;
        resetCall();
        // Such as a home that has just started: the person can try again.
        setLostCall(lostBefore.current);
      }),
      // Any other `voice.closed` leaves the call on: a typed turn in it that
      // ends, or the late end of an earlier call.
      bridge.on("voice.closed", (_, envelope) => {
        if (ofThisCall(envelope.re)) resetCall();
        setSpokenOpen(false);
        setServerHears(false);
        setTurnMuted(false);
      }),
      bridge.on("voice.text", (message) => {
        if (message.from === "heard") setSpokenOpen(true);
      }),
      // The connection dropped: the call is lost with it.
      bridge.on("session.connect_failed", loseCall),
      // A new session (after a lost connection) starts with no call.
      bridge.on("session.welcome", loseCall),
    ];
    return () => {
      for (const stop of stops) stop();
    };
  }, [bridge, resetCall]);

  const startWithAssistant = (id: string, name = "Assistant") => {
    if (id === "" || !signedIn) return false;
    setCallAssistant({ assistantId: id, name });
    startWith.current = id;
    call.startCall();
    return true;
  };

  const live = call.callOn || conversationOpen;
  const heard = owner !== undefined && (serverHears || owner.talkKeyOn);
  return {
    assistantId,
    assistantName,
    /** The call a button of this page started. */
    call,
    /** The id of its `call.start`, while it is on. */
    buttonCall: call.callOn ? callStart : undefined,
    /** A call, or a conversation that opens the stage. */
    live,
    /** Also a conversation of the wake phrase or the key. */
    talking: live || spokenOpen || heard,
    /**
     * The assistant hears the person, or works on what it heard: by the key,
     * the wake phrase or a follow-up.
     */
    heard,
    spokenOpen,
    muted,
    toggleMute,
    end,
    /** Whether a call can start: there is an assistant, and home is there. */
    canStart: assistantId !== "" && signedIn,
    /** The assistant of a call that ended because the connection was lost. */
    lostCall,
    /**
     * Start a call with the assistant that is shown. False when it cannot. It
     * takes nothing: a button may give it its click.
     */
    start: () => startWithAssistant(assistantId, assistantName),
    /** The same, with the assistant of the lost call. */
    callAgain: () =>
      startWithAssistant(lostCall?.assistantId ?? "", lostCall?.name),
  };
}
