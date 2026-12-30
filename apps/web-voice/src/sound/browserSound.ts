// Joins a call, and the recording of the person's voice, with the sound of the
// browser: it opens the microphone at the touch that starts one, lets go of it
// while the page is hidden, and says what is wrong when it does not work.
import type { Bridge, Capabilities, MessageId, Messages } from "@heem/bridge";
import type { CoreSound, Recorded, TakeKind } from "@heem/bridge/core-sound";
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

/** Why the microphone is wanted. It goes to one of them at a time. */
type Purpose = "recording" | "call";

export interface RecordingEvents {
  onRecorded(recorded: Recorded): void;
  /** The page went out of view: the recording waits for the next take. */
  onPaused(): void;
  /** The take is dropped, since nothing can be heard. */
  onFailed(problem: SoundProblem): void;
  /** The person did allow the microphone, after `onFailed` said `refused`. */
  onAllowed(): void;
}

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
  /**
   * Record one take, at a touch or right after the take before. It goes before a
   * call, which is muted meanwhile.
   */
  startTake(kind: TakeKind, events: RecordingEvents): void;
  /** Drops a take that runs. A call that is on stays muted. */
  pauseRecording(): void;
  /** Drops a take that runs. A call that is on is heard again. */
  endRecording(): void;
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
  /** The recording that is on, with the take it is at. */
  let recording:
    | { kind: TakeKind; events: RecordingEvents; isPaused: boolean }
    | undefined;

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
  /**
   * The core has the sound: only while it is wanted and the browser plays. The
   * microphone goes the same way, so a recording needs it too.
   */
  let isJoined = false;
  let hasNoSound = false;
  let playingCheck: ReturnType<typeof setTimeout> | undefined;

  /** What the microphone goes to now. */
  let hearing: Purpose | undefined;
  /** The number of this time of listening, see `CoreSound.listen`. */
  let listening = 0;

  // What was told last, so that only a change is told.
  let isMutedAtHome = false;
  let toldCapabilities = "";
  let toldProblem: SoundProblem | undefined;

  const isVisible = () => page.visibilityState === "visible";
  const hasMicrophone = () =>
    microphone !== undefined && !isLost && isVisible();

  /** Something needs the browser's sound. A muted call does too. */
  const isWanted = () => isRecording() || call !== undefined;
  const isRecording = () => recording !== undefined && !recording.isPaused;

  /** The page said that it has to be allowed, and the browser still asks. */
  const isAnswerLate = () => isOpening && microphoneProblem !== undefined;

  /**
   * What the microphone has to go to. None while the whole way from it to the
   * core does not work.
   */
  const purpose = (): Purpose | undefined => {
    if (!hasMicrophone() || !isJoined) return undefined;
    // First: no word of a recording may be heard in the call, also not while it
    // is paused.
    if (recording) return recording.isPaused ? undefined : "recording";
    return call !== undefined && !isMuted ? "call" : undefined;
  };

  /** It is not known yet whether the microphone and the sound will work. */
  const isStarting = () =>
    isVisible() &&
    ((isOpening && !microphoneProblem) ||
      (output !== undefined && !isJoined && !hasNoSound));

  const whatIsWrong = (): SoundProblem | undefined =>
    microphoneProblem ?? (hasNoSound ? "no_sound" : undefined);
  const problem = () => (call === undefined ? undefined : whatIsWrong());

  const tellMute = (muted: boolean) => {
    // The silence goes first: it ends the turn of what was said until now.
    if (muted && !isMutedAtHome) core.microphoneQuiet();
    isMutedAtHome = muted;
    return bridge.send("call.mute", { muted });
  };

  const tellCapabilities = () => {
    // What a recording opens is not there for home to use.
    if (recording && call === undefined) return;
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
    if (!hearing) return;
    if (hearing === "recording") core.endRecording();
    else core.listen(undefined);
    hearing = undefined;
    output?.hear(undefined);
  };

  /** Join the microphone with the core, or take it away, as it now stands. */
  const applyHearing = () => {
    const next = purpose();
    if (next === hearing) return;
    stopListening();
    if (!next || !microphone || !output) return;
    // Before the first word is recorded, home knows that the person is muted.
    if (recording && call !== undefined && !isMutedAtHome) tellMute(true);
    hearing = next;
    listening++;
    if (recording) core.startTake(listening, recording.kind);
    else core.listen(listening);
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
    const isHeard = hearing === "call";
    if (call !== undefined && !isStarting() && isMutedAtHome === isHeard) {
      tellMute(!isHeard);
    }
    const wrong = whatIsWrong();
    if (recording && !recording.isPaused && wrong) {
      const { events } = recording;
      // Both come back here, for the call that may go on.
      if (isAnswerLate()) pauseRecording();
      else endRecording();
      events.onFailed(wrong);
      return;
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
      if (isOutputReady && !isJoined && isWanted()) {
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
    if (!isWanted()) return;
    // Once for each interruption: more changes do not put the check off.
    if (playingCheck !== undefined || hasNoSound) return;
    // iOS stops it in a phone call, and does not always start it again.
    if (isVisible()) output.resume();
    playingCheck = setTimeout(() => {
      playingCheck = undefined;
      if (!output || output.isPlaying()) return;
      // A recording waits for the person's answer about the microphone: with one
      // that is open, a browser plays without another touch.
      if (recording && call === undefined && isOpening) return checkPlaying();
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
    let isLate = false;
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
      isLate = isAnswerLate();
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
    if (recording && microphone && !isJoined) {
      // The whole wait again, from now.
      clearTimeout(playingCheck);
      playingCheck = undefined;
      checkPlaying();
    }
    update();
    if (isLate && recording?.isPaused) recording.events.onAllowed();
  };

  /** Everything a call or a recording needs. It opens what is not open. */
  const openSound = () => {
    if (isClosed) return;
    openOutput();
    if (output) void openMicrophone();
    else if (!devices.mayOpenMicrophone()) microphoneProblem = "no_certificate";
    update();
  };

  /** Let go of the sound, once nothing wants it. */
  const releaseSound = () => {
    if (isWanted()) return;
    clearTimeout(playingCheck);
    playingCheck = undefined;
    // What the assistant was saying stops now, not once home has heard of it.
    leaveCore();
    if (!keepsMicrophone || !hasMicrophone()) closeMicrophone();
  };

  const callOver = () => {
    if (call === undefined) return;
    call = undefined;
    releaseSound();
    update();
  };

  const pauseRecording = () => {
    if (!recording || recording.isPaused) return;
    recording.isPaused = true;
    if (hearing === "recording") stopListening();
    if (!isAnswerLate()) releaseSound();
    update();
  };

  const endRecording = () => {
    if (!recording) return;
    recording = undefined;
    // Also with nothing else to hear: the take ends before the way to the core.
    if (hearing === "recording") stopListening();
    releaseSound();
    update();
  };

  const send: Bridge["send"] = (type, body, options) => {
    if (type === "call.mute" && call !== undefined) {
      isMuted = (body as Messages["call.mute"]).muted;
      applyHearing();
      const id = tellMute(hearing !== "call");
      update();
      return id;
    }
    if (type === "call.end" && hearing === "call") stopListening();
    const id = bridge.send(type, body, options);
    if (type === "call.start") {
      call = id;
      isMuted = false;
      isMutedAtHome = false;
      openSound();
    }
    if (type === "call.end") callOver();
    return id;
  };

  const onVisibility = () => {
    if (!isVisible()) {
      const paused = isRecording() ? recording : undefined;
      pauseRecording();
      // What the assistant says goes on: only the microphone is let go of.
      closeMicrophone();
      update();
      paused?.events.onPaused();
    } else if (call !== undefined) openSound();
    else if (output) openOutput();
  };
  page.addEventListener("visibilitychange", onVisibility);

  const stops = [
    core.onRecorded((recorded) => {
      // One of an earlier recording can still be on its way.
      if (hearing !== "recording" || recorded.recordingNumber !== listening) {
        return;
      }
      recording?.events.onRecorded(recorded);
    }),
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
      openSound();
    },
    startTake(kind, events) {
      if (isClosed) return;
      if (!isVisible()) {
        recording = { kind, events, isPaused: true };
        return events.onPaused();
      }
      // Known at once, so that nothing else is told as what is wrong.
      if (!devices.mayOpenMicrophone()) {
        return events.onFailed("no_certificate");
      }
      // What was wrong before, such as in the call, is tried anew.
      if (!isRecording() && microphoneProblem) closeMicrophone();
      recording = { kind, events, isPaused: false };
      // The next take of the same recording.
      if (hearing === "recording") return core.startTake(listening, kind);
      if (hasNoSound) closeOutput();
      openSound();
    },
    pauseRecording,
    endRecording,
    close() {
      isClosed = true;
      for (const stop of stops) stop();
      page.removeEventListener("visibilitychange", onVisibility);
      call = undefined;
      recording = undefined;
      closeMicrophone();
      closeOutput();
      listeners.clear();
    },
  };
}
