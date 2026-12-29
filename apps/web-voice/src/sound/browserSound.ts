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

/**
 * How long the person may take to allow the microphone, before the page says that
 * it has to be allowed. A browser does not always tell that they closed its
 * question.
 */
export const ALLOWING_WAIT_MS = 5000;

export interface BrowserSound {
  /**
   * The bridge for the screens. It is the one that was given, and it notices the
   * messages of a call on their way, so the shared call screens work as they are.
   */
  bridge: Bridge;
  /** Only in a call. */
  problem(): SoundProblem | undefined;
  /** Called when the problem changed. Gives a function that stops it. */
  subscribe(listener: () => void): () => void;
  /** Call it at a touch. Talking goes on in the same call once it works. */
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
  let isClosed = false;

  /** The `call.start` of the call that is on. */
  let call: MessageId | undefined;
  /** The person muted this call. */
  let isMuted = false;

  let microphone: OpenMicrophone | undefined;
  /** It is open, and gone or silent by itself. */
  let isLost = false;
  let microphoneProblem: MicrophoneFailure | undefined;
  /** Counts the openings. One that was overtaken gives its microphone back. */
  let openings = 0;
  let isOpening = false;
  let allowingCheck: ReturnType<typeof setTimeout> | undefined;

  let output: SoundOutput | undefined;
  let isOutputReady = false;
  /** The core has the sound: only in a call and while the browser plays. */
  let isJoined = false;
  let hasNoSound = false;
  let playingCheck: ReturnType<typeof setTimeout> | undefined;

  /** The microphone goes to home now. */
  let isListening = false;
  /** The number of this time of listening, see `CoreSound.listen`. */
  let listening = 0;

  // What was told last, so that only a change is told.
  let isMutedAtHome = false;
  let toldCapabilities = "";
  let toldProblem: SoundProblem | undefined;

  const isVisible = () => page.visibilityState === "visible";
  const hasMicrophone = () =>
    microphone !== undefined && !isLost && isVisible();

  /** The person is heard: the whole way from the microphone to home works. */
  const isHeard = () =>
    call !== undefined && !isMuted && hasMicrophone() && isJoined;

  /** It is not known yet whether the microphone and the sound will work. */
  const isStarting = () =>
    isVisible() &&
    ((isOpening && !microphoneProblem) ||
      (output !== undefined && !isJoined && !hasNoSound));

  const problem = () => {
    if (call === undefined) return undefined;
    return microphoneProblem ?? (hasNoSound ? "no_sound" : undefined);
  };

  const tellMute = (muted: boolean) => {
    // The silence goes first: it ends the turn of what was said until now.
    if (muted && !isMutedAtHome) core.microphoneQuiet();
    isMutedAtHome = muted;
    return bridge.send("call.mute", { muted });
  };

  const tellCapabilities = () => {
    const now: Capabilities = { ...capabilities };
    if (hasMicrophone()) now.microphone = true;
    if (isJoined && isVisible()) now.speaker = true;
    const text = JSON.stringify(now);
    if (text === toldCapabilities) return;
    toldCapabilities = text;
    bridge.send("session.capabilities", { capabilities: now });
  };
  // The core says these with its hello.
  toldCapabilities = JSON.stringify(capabilities);

  /**
   * No frame goes out after this, also none that is on its way. So it comes
   * before the message that says that the person is not heard.
   */
  const stopListening = () => {
    if (!isListening) return;
    isListening = false;
    core.listen(undefined);
    output?.hear(undefined);
  };

  /** Join the microphone with the core, or take it away, as it now stands. */
  const applyHearing = () => {
    if (!isHeard()) {
      stopListening();
      return;
    }
    if (isListening || !microphone || !output) return;
    isListening = true;
    listening++;
    core.listen(listening);
    try {
      output.hear({ microphone, listening });
    } catch (error) {
      // Firefox does so for a microphone with a rate of its own.
      console.warn("web app: the microphone cannot be joined", error);
      closeMicrophone();
      microphoneProblem = "taken";
    }
  };

  /** Call it after every change: it brings the browser and home up to date. */
  const update = () => {
    if (isClosed) return;
    applyHearing();
    if (call !== undefined && !isStarting() && isMutedAtHome === isListening) {
      tellMute(!isListening);
    }
    tellCapabilities();
    if (problem() === toldProblem) return;
    toldProblem = problem();
    for (const listener of listeners) listener();
  };

  const leaveCore = () => {
    stopListening();
    if (!isJoined) return;
    isJoined = false;
    core.leave();
    output?.closeCorePort();
  };

  /** Let the audio context go. The next `openOutput` makes a new one. */
  const closeOutput = () => {
    clearTimeout(playingCheck);
    playingCheck = undefined;
    leaveCore();
    output?.close();
    output = undefined;
    isOutputReady = false;
  };

  /**
   * The core has the speaker only while the browser plays. Without one the speech
   * counts as heard, so that an answer never waits for a browser that is silent.
   */
  const checkPlaying = () => {
    if (!output) return;
    if (output.isPlaying()) {
      clearTimeout(playingCheck);
      playingCheck = undefined;
      hasNoSound = false;
      if (isOutputReady && !isJoined && call !== undefined) {
        try {
          core.join(output.openCorePort());
          isJoined = true;
        } catch (error) {
          failOutput(error);
          return;
        }
      }
      update();
      return;
    }
    // Nothing has to play outside a call.
    if (call === undefined) return;
    // Once for each interruption: more changes do not put the check off.
    if (playingCheck !== undefined || hasNoSound) return;
    // iOS stops it in a phone call, and does not always start it again.
    if (isVisible()) output.resume();
    playingCheck = setTimeout(() => {
      playingCheck = undefined;
      if (!output || output.isPlaying()) return;
      leaveCore();
      hasNoSound = true;
      update();
    }, PLAYING_WAIT_MS);
  };

  /** This browser cannot play at all, or not now. */
  const failOutput = (error: unknown) => {
    console.warn("web app: this browser plays no sound", error);
    closeOutput();
    hasNoSound = true;
    // Without the way to the core it would be open for nothing. What is wrong
    // with the microphone itself is still told, such as the certificate.
    if (microphone) closeMicrophone();
    update();
  };

  /** At a touch, or when the page is seen again. */
  const openOutput = () => {
    hasNoSound = false;
    if (!output) {
      try {
        const opened = devices.openOutput(checkPlaying);
        output = opened;
        opened.ready.then(
          () => {
            if (output !== opened) return;
            isOutputReady = true;
            checkPlaying();
          },
          (error: unknown) => {
            if (output === opened) failOutput(error);
          },
        );
      } catch (error) {
        failOutput(error);
        return;
      }
    }
    output.resume();
    checkPlaying();
  };

  const closeMicrophone = () => {
    openings++;
    clearTimeout(allowingCheck);
    isOpening = false;
    isLost = false;
    microphoneProblem = undefined;
    stopListening();
    microphone?.close();
    microphone = undefined;
  };

  const openMicrophone = async () => {
    // One that waits too long is given up for a new one.
    if (isOpening && !microphoneProblem) return;
    if (microphone && !isLost) return;
    closeMicrophone();
    isOpening = true;
    const opening = openings;
    const isOvertaken = () => opening !== openings;
    allowingCheck = setTimeout(() => {
      microphoneProblem = "refused";
      update();
    }, ALLOWING_WAIT_MS);
    try {
      const opened = await devices.openMicrophone({
        onLost: () => {
          if (isOvertaken()) return;
          isLost = true;
          microphoneProblem = "taken";
          update();
        },
        onBack: () => {
          if (isOvertaken()) return;
          isLost = false;
          microphoneProblem = undefined;
          openOutput();
        },
      });
      if (isOvertaken()) {
        opened.close();
        return;
      }
      microphoneProblem = undefined;
      // The browser cannot play, so there is no way to the core.
      if (output) microphone = opened;
      else opened.close();
    } catch (error) {
      if (isOvertaken()) return;
      // The call stays: the person can type in it, and try again.
      microphoneProblem =
        error instanceof MicrophoneError ? error.failure : "taken";
    }
    clearTimeout(allowingCheck);
    isOpening = false;
    update();
  };

  /** Everything a call needs. It opens what is not open. */
  const openForCall = () => {
    if (isClosed) return;
    openOutput();
    if (output) void openMicrophone();
    else if (!devices.mayOpenMicrophone()) microphoneProblem = "no_certificate";
    update();
  };

  const callOver = () => {
    if (call === undefined) return;
    call = undefined;
    clearTimeout(playingCheck);
    playingCheck = undefined;
    // What the assistant was saying stops now, not once home has heard of it.
    leaveCore();
    if (!keepsMicrophone || !hasMicrophone()) closeMicrophone();
    update();
  };

  const send: Bridge["send"] = (type, body, options) => {
    if (type === "call.mute" && call !== undefined) {
      isMuted = (body as Messages["call.mute"]).muted;
      applyHearing();
      const id = tellMute(!isListening);
      update();
      return id;
    }
    if (type === "call.end") stopListening();
    const id = bridge.send(type, body, options);
    if (type === "call.start") {
      call = id;
      isMuted = false;
      isMutedAtHome = false;
      openForCall();
    }
    if (type === "call.end") callOver();
    return id;
  };

  const onVisibility = () => {
    if (!isVisible()) {
      // What the assistant says goes on: only the microphone is let go of.
      closeMicrophone();
      update();
    } else if (call !== undefined) openForCall();
    else if (output) openOutput();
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
      // Home has those of the hello now.
      toldCapabilities = JSON.stringify(capabilities);
      update();
    }),
  ];

  return {
    bridge: { ...bridge, send },
    problem,
    subscribe(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    tryAgain() {
      if (call === undefined) return;
      // Safari can leave one that was interrupted silent for good.
      if (hasNoSound) closeOutput();
      openForCall();
    },
    close() {
      isClosed = true;
      for (const stop of stops) stop();
      page.removeEventListener("visibilitychange", onVisibility);
      call = undefined;
      closeMicrophone();
      closeOutput();
      listeners.clear();
    },
  };
}
