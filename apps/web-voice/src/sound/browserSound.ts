// Joins a call with the sound of the browser: it opens the microphone at the
// touch that starts the call, lets go of it while the page is hidden, and says
// what is wrong when talking does not work.
import type { Bridge, Capabilities, MessageId, Messages } from "@heem/bridge";
import type { CoreSound } from "@heem/bridge/core-sound";
import {
  MicrophoneError,
  type MicrophoneFailure,
  type OpenMicrophone,
  type SoundDevices,
  type SoundOutput,
} from "./soundDevices";

/** What is wrong. `no_sound`: the browser does not play, or not without a touch. */
export type SoundProblem = MicrophoneFailure | "no_sound";

/** How long the browser may take to start playing. */
export const PLAYING_WAIT_MS = 1000;

export interface BrowserSound {
  /**
   * The bridge for the screens. It is the one that was given, and it notices the
   * messages of a call on their way, so the shared call screens work as they are.
   */
  bridge: Bridge;
  problem(): SoundProblem | undefined;
  /** Called when the problem changed. Gives a function that stops it. */
  subscribe(listener: () => void): () => void;
  /** Call it at a touch. In a call, talking goes on once it works. */
  tryAgain(): void;
  close(): void;
}

export function createBrowserSound({
  bridge,
  core,
  devices,
  page,
  capabilities,
  keepsMicrophone,
}: {
  bridge: Bridge;
  core: CoreSound;
  devices: SoundDevices;
  page: Document;
  /** What this browser says it can do while it has no sound. */
  capabilities: Capabilities;
  /**
   * Keep the microphone after a call while the page is visible. For iOS, which
   * asks the person again each time it is opened.
   */
  keepsMicrophone: boolean;
}): BrowserSound {
  const listeners = new Set<() => void>();
  let microphoneProblem: MicrophoneFailure | undefined;
  let hasNoSound = false;
  /** The `call.start` of the call that is on. */
  let call: MessageId | undefined;
  /** The person muted this call. */
  let isMuted = false;
  /** What the server was told last of this call. */
  let isMutedAtHome = false;
  let microphone: OpenMicrophone | undefined;
  let output: SoundOutput | undefined;
  let isOutputReady = false;
  let isClosed = false;
  /** Counts the openings. One that was overtaken gives its microphone back. */
  let openings = 0;
  let isOpening = false;
  let isLost = false;

  const isVisible = () => page.visibilityState === "visible";
  const tellListeners = () => {
    for (const listener of listeners) listener();
  };
  const setProblem = (next: MicrophoneFailure | undefined) => {
    if (microphoneProblem === next) return;
    microphoneProblem = next;
    tellListeners();
  };
  const setNoSound = (next: boolean) => {
    if (hasNoSound === next) return;
    hasNoSound = next;
    tellListeners();
  };

  /** The person is heard: in a call that is not muted, with a microphone. */
  const isHeard = () =>
    call !== undefined &&
    !isMuted &&
    isVisible() &&
    microphone !== undefined &&
    !isLost;

  /** Join the microphone with the core, or take it away, as it now stands. */
  const applyHearing = () => {
    output?.hear(isHeard() ? microphone : undefined);
  };

  /**
   * Tell the server whether it hears the person. The silence goes first, so that
   * it ends the turn of what was said until now.
   */
  const tellMute = () => {
    if (call === undefined || isMutedAtHome === !isHeard()) return;
    isMutedAtHome = !isMutedAtHome;
    if (isMutedAtHome) core.microphoneQuiet();
    bridge.send("call.mute", { muted: isMutedAtHome });
  };

  const hearingChanged = () => {
    applyHearing();
    tellMute();
  };

  const tellCapabilities = () => {
    const hasSound = isOutputReady && isVisible();
    bridge.send("session.capabilities", {
      capabilities: hasSound
        ? { ...capabilities, microphone: true, speaker: true }
        : capabilities,
    });
  };

  const checkPlaying = () => {
    if (output?.isPlaying()) setNoSound(false);
  };

  /** At a touch, or when the page is seen again. */
  const openOutput = () => {
    if (!output) {
      let opened: SoundOutput;
      try {
        opened = devices.openOutput(checkPlaying);
      } catch (error) {
        console.warn("web app: this browser plays no sound", error);
        setNoSound(true);
        return;
      }
      output = opened;
      opened.ready.then(
        () => {
          if (isClosed || output !== opened) return;
          isOutputReady = true;
          core.join(opened.corePort);
          tellCapabilities();
        },
        (error: unknown) => {
          console.warn("web app: this browser plays no sound", error);
          if (output !== opened) return;
          opened.close();
          output = undefined;
          setNoSound(true);
        },
      );
    }
    output.resume();
    setTimeout(() => {
      if (!isClosed && isVisible() && output && !output.isPlaying()) {
        setNoSound(true);
      }
    }, PLAYING_WAIT_MS);
  };

  const closeMicrophone = () => {
    openings++;
    isOpening = false;
    isLost = false;
    const open = microphone;
    microphone = undefined;
    applyHearing();
    open?.close();
  };

  const openMicrophone = async () => {
    if (microphone && !isLost) {
      hearingChanged();
      return;
    }
    if (isOpening) return;
    closeMicrophone();
    isOpening = true;
    const opening = openings;
    const isOvertaken = () => opening !== openings;
    try {
      const opened = await devices.openMicrophone({
        onLost: () => {
          if (isOvertaken()) return;
          isLost = true;
          hearingChanged();
          if (call !== undefined) setProblem("taken");
        },
        onBack: () => {
          if (isOvertaken()) return;
          isLost = false;
          setProblem(undefined);
          hearingChanged();
        },
      });
      if (isOvertaken()) {
        opened.close();
        return;
      }
      isOpening = false;
      microphone = opened;
      setProblem(undefined);
      hearingChanged();
    } catch (error) {
      if (isOvertaken()) return;
      isOpening = false;
      setProblem(error instanceof MicrophoneError ? error.failure : "taken");
      // The call stays: the person can type in it, and try again.
      hearingChanged();
    }
  };

  const callOver = () => {
    if (call === undefined) return;
    call = undefined;
    if (keepsMicrophone && microphone && !isLost) applyHearing();
    else closeMicrophone();
    setProblem(undefined);
  };

  const startCall = (id: MessageId) => {
    call = id;
    isMuted = false;
    // A call begins unmuted, and no sound goes out until there is a microphone.
    isMutedAtHome = false;
    openOutput();
    void openMicrophone();
  };

  const send: Bridge["send"] = (type, body, options) => {
    if (type === "call.mute" && call !== undefined) {
      isMuted = (body as Messages["call.mute"]).muted;
      applyHearing();
      const muted = !isHeard();
      if (muted && !isMutedAtHome) core.microphoneQuiet();
      isMutedAtHome = muted;
      return bridge.send("call.mute", { muted }, options);
    }
    const id = bridge.send(type, body, options);
    if (type === "call.start") startCall(id);
    if (type === "call.end") callOver();
    return id;
  };

  const onVisibility = () => {
    if (output) tellCapabilities();
    if (isVisible()) {
      if (output) openOutput();
      if (call !== undefined) void openMicrophone();
      return;
    }
    // What the assistant says goes on: only the microphone is let go of.
    closeMicrophone();
    tellMute();
  };
  page.addEventListener("visibilitychange", onVisibility);

  const stops = [
    bridge.on("voice.closed", (_, { re }) => {
      if (re !== undefined && re === call) callOver();
    }),
    bridge.on("permission.denied", (_, { re }) => {
      if (re !== undefined && re === call) callOver();
    }),
    // The call is lost with its connection.
    bridge.on("session.connect_failed", callOver),
    bridge.on("session.welcome", () => {
      callOver();
      if (isOutputReady) tellCapabilities();
    }),
  ];

  return {
    bridge: { ...bridge, send },
    problem: () => microphoneProblem ?? (hasNoSound ? "no_sound" : undefined),
    subscribe(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    tryAgain() {
      openOutput();
      if (call !== undefined) void openMicrophone();
      else setProblem(undefined);
    },
    close() {
      isClosed = true;
      for (const stop of stops) stop();
      page.removeEventListener("visibilitychange", onVisibility);
      call = undefined;
      closeMicrophone();
      core.leave();
      output?.close();
      output = undefined;
      listeners.clear();
    },
  };
}
