// Joins a call, the recording of the person's voice and the wake word with the
// sound of the browser: it opens the microphone at the touch that starts one,
// lets go of it while the page is hidden, and says what is wrong when it does not
// work.
import type { Bridge, Capabilities, MessageId, Messages } from "@heem/bridge";
import type { CoreSound, Recorded, TakeKind } from "@heem/bridge/core-sound";
import { TOUCHES } from "../touches";
import type { RingPlayer } from "./ringPlayer";
import {
  MicrophoneError,
  type MicrophoneFailure,
  type OpenMicrophone,
  type SoundDevices,
  type SoundOutput,
} from "./soundDevices";

/** What is wrong. `no_sound`: the browser does not play, or not without a touch. */
export type SoundProblem = MicrophoneFailure | "no_sound";

/**
 * Why the wake word is not heard. `needs_touch`: the browser may ask the person
 * for the microphone, or does not play yet, so it waits for a touch.
 */
export type WakeWordProblem = MicrophoneFailure | "needs_touch";

/** How long the browser may take to start playing. */
export const PLAYING_WAIT_MS = 1000;

/**
 * How long the person may take to allow the microphone, before the page says that
 * it has to be allowed. A browser does not always tell that they closed its
 * question.
 */
export const ALLOWING_WAIT_MS = 5000;

/** Why the microphone is wanted. It goes to one of them at a time, the first. */
type Purpose = "recording" | "call" | "wake_word";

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
  /** Only outside a call and a recording, while home can be reached. */
  wakeWordProblem(): WakeWordProblem | undefined;
  /** Whether home hears the wake word from here now. */
  hearsWakeWord(): boolean;
  /**
   * A call, a conversation or a recording is on, which a new page would end. Not
   * while the page only listens for the wake word.
   */
  isInUse(): boolean;
  /** Called when one of these four changed. Gives a function that stops it. */
  subscribe(listener: () => void): () => void;
  /**
   * Listen for the wake word while the page is in view, or not any more.
   * `isTouched`: called in the touch itself, so the browser may ask the person.
   */
  setWakeWord(isOn: boolean, isTouched: boolean): void;
  /**
   * Call it at a touch, for what begins only a moment later: the browser counts
   * the touch as leave to play. It opens no microphone.
   */
  takeTouch(): void;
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
  place,
  capabilities,
  ringPlayer,
  keepsMicrophone,
}: {
  bridge: Bridge;
  core: CoreSound;
  devices: SoundDevices;
  page: Document;
  /**
   * Whether this tab surely has the web app. A page that is seen again first asks
   * the browser, and counts as out of view until it knows.
   */
  place: {
    isSure(): boolean;
    subscribe(listener: () => void): () => void;
  };
  /** What this browser says it can do while it has no sound. */
  capabilities: Capabilities;
  /**
   * Whether an alarm would be heard now. It has a sound of its own, and is told
   * here since home takes all capabilities in one message.
   */
  ringPlayer: Pick<RingPlayer, "canRingNow" | "subscribe">;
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

  /** The person switched on that the wake word is heard. */
  let isWakeWordOn = false;
  /** Home has this browser signed in on the open connection. */
  let isConnected = false;
  /** The browser may be asked for its sound: there was a touch, or it asks nobody. */
  let isStarted = false;
  /** Without a touch it did not work. Until something is heard. */
  let needsTouch = false;
  /** Counts the looks at what the browser allows. Only the last one counts. */
  let looks = 0;
  /** The person muted a conversation that is no call. It ends with it. */
  let isTurnMuted = false;
  /** Words were spoken, and their conversation is not over, also when it is no call. */
  let isSpokenOpen = false;
  /**
   * Home is in a conversation with this page, by the state that it sends: from the
   * wake word on, before any word is written. It says `idle` while it only waits for
   * the wake word, so an end that is missed does not last.
   */
  let isConversing = false;
  /** Ended here, until home says so: what is still on its way must not sound. */
  let isEnding = false;

  let microphone: OpenMicrophone | undefined;
  /** It is open, and gone or silent by itself. */
  let isLost = false;
  let microphoneProblem: MicrophoneFailure | undefined;
  /** Counts the openings. One that was overtaken gives its microphone back. */
  let openings = 0;
  let isOpening = false;
  let allowingCheck: ReturnType<typeof setTimeout> | undefined;
  /** The opening of a recording that the browser still asked about at a hiding. */
  let lateOpening: number | undefined;
  /** The person did allow that one. */
  let isAllowedLate = false;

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
  // The core says these with its hello.
  let toldCapabilities = capabilities;
  let toldListeners = "";

  const isVisible = () => page.visibilityState === "visible" && place.isSure();
  let wasVisible = isVisible();
  const hasMicrophone = () =>
    microphone !== undefined && !isLost && isVisible();

  /**
   * Also while the page is hidden, where only the microphone is let go of: the
   * assistant finishes what it says.
   */
  const wantsWakeWord = () => isWakeWordOn && isConnected && isStarted;

  /** Something needs the browser's sound. A muted call does too. */
  const isWanted = () => isRecording() || call !== undefined || wantsWakeWord();
  const isRecording = () => recording !== undefined && !recording.isPaused;

  /** The page said that it has to be allowed, and the browser still asks. */
  const isAnswerLate = () => isOpening && microphoneProblem !== undefined;

  /**
   * What the microphone has to go to. None while the whole way from it to the
   * core does not work.
   */
  const purpose = (): Purpose | undefined => {
    if (!hasMicrophone() || !isJoined) return undefined;
    // First: no word of a recording may be heard at home, also not while it is
    // paused.
    if (recording) return recording.isPaused ? undefined : "recording";
    if (call !== undefined) return isMuted ? undefined : "call";
    return wantsWakeWord() && !isTurnMuted ? "wake_word" : undefined;
  };

  /** It is not known yet whether the microphone and the sound will work. */
  const isStarting = () =>
    isVisible() &&
    ((isOpening && !microphoneProblem) ||
      (output !== undefined && !isJoined && !hasNoSound));

  const whatIsWrong = (): SoundProblem | undefined =>
    microphoneProblem ?? (hasNoSound ? "no_sound" : undefined);
  const problem = () => (call === undefined ? undefined : whatIsWrong());
  const wakeWordProblem = (): WakeWordProblem | undefined => {
    if (!isWakeWordOn || !isConnected || call !== undefined || recording) {
      return undefined;
    }
    if (microphoneProblem) return microphoneProblem;
    return needsTouch || hasNoSound ? "needs_touch" : undefined;
  };
  const hearsWakeWord = () => hearing === "wake_word";
  const isInUse = () =>
    call !== undefined || recording !== undefined || isConversing;

  const tellMute = (muted: boolean) => {
    // The silence goes first: it ends the turn of what was said until now.
    if (muted && !isMutedAtHome) core.microphoneQuiet();
    isMutedAtHome = muted;
    return bridge.send("call.mute", { muted });
  };

  const tellCapabilities = () => {
    const told = toldCapabilities;
    // What a recording opens is not there for home to use. And while a
    // conversation ends, the speaker is back in a moment.
    const staysAsTold = (recording && call === undefined) || isEnding;
    const now: Capabilities = { ...capabilities };
    if (staysAsTold ? told.microphone : hasMicrophone()) now.microphone = true;
    if (staysAsTold ? told.speaker : isJoined && isVisible()) {
      now.speaker = true;
    }
    // Without home it is told once home is back.
    if (isConnected ? ringPlayer.canRingNow() : told.can_ring_now) {
      now.can_ring_now = true;
    }
    if (JSON.stringify(now) === JSON.stringify(told)) return;
    toldCapabilities = now;
    bridge.send("session.capabilities", { capabilities: now });
  };

  /**
   * No frame goes out after this, also none that is on its way. So it comes
   * before the message that says that the person is not heard. `next`: what the
   * microphone goes to after it.
   */
  const stopListening = (next?: Purpose) => {
    if (!hearing) return;
    const before = hearing;
    if (before === "recording") core.endRecording();
    else core.listen(undefined);
    hearing = undefined;
    output?.hear(undefined);
    // No mute goes with it, so the silence alone ends the turn of what was said.
    if (before === "wake_word" && next !== "call") core.microphoneQuiet();
  };

  /** Join the microphone with the core, or take it away, as it now stands. */
  const applyHearing = () => {
    const next = purpose();
    if (next === hearing) return;
    stopListening(next);
    if (!next || !microphone || !output) return;
    // Before the first word is recorded, home knows that the person is muted.
    if (recording && call !== undefined && !isMutedAtHome) tellMute(true);
    hearing = next;
    needsTouch = false;
    listening++;
    if (recording) core.startTake(listening, recording.kind);
    else core.listen(listening, call === undefined ? "wake_word" : "call");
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
      // Not its end: the page still shows it, so nobody else hears the person. It
      // comes back here, for the call that may go on.
      pauseRecording();
      events.onFailed(wrong);
      return;
    }
    tellCapabilities();
    followTouches(wakeWordProblem() === "needs_touch");
    const now = `${problem()} ${wakeWordProblem()} ${hearsWakeWord()} ${isInUse()}`;
    if (now === toldListeners) return;
    toldListeners = now;
    for (const listener of listeners) listener();
  };

  /**
   * Any touch on the page starts it, not only the one on the button. It is seen on
   * its way down, so that no page can keep it, and goes on to where it was meant.
   */
  const followTouches = (isFollowed: boolean) => {
    for (const touch of TOUCHES) {
      if (isFollowed) page.addEventListener(touch, onAnyTouch, true);
      else page.removeEventListener(touch, onAnyTouch, true);
    }
  };
  const onAnyTouch = ({ target }: Event) => {
    // Whoever touches the switch itself may be switching it off: it says so.
    const isSwitch =
      target instanceof Element && target.closest("[data-listening-switch]");
    if (!isSwitch) tryAgain();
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
      if (isOutputReady && !isJoined && isWanted() && !isEnding) {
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
      // Outside a call it waits for the person's answer about the microphone:
      // with one that is open, a browser plays without another touch.
      if (call === undefined && isOpening && !microphoneProblem) {
        return checkPlaying();
      }
      leaveCore();
      hasNoSound = true;
      // The browser's sign for it must not say that somebody listens.
      if (call === undefined && !recording && !microphoneProblem) {
        needsTouch = true;
        closeMicrophone();
      }
      update();
    }, PLAYING_WAIT_MS);
  };

  /** This browser cannot play at all, or not now. */
  const failOutput = (error: unknown) => {
    console.warn("web app: this browser plays no sound", error);
    closeOutput();
    hasNoSound = true;
    needsTouch = isWakeWordOn;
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
    // Once it is seen, `onVisibility` opens it for what still wants it.
    if (!isVisible()) return;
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
        if (opening === lateOpening) {
          isAllowedLate = true;
          tellAllowedLate();
        }
        return;
      }
      isLate = isAnswerLate();
      microphoneProblem = undefined;
      // The person just allowed it: the wake word may use it too.
      isStarted = true;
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

  /** Everything that a purpose needs. It opens what is not open. */
  const openSound = () => {
    if (isClosed) return;
    openOutput();
    if (output) void openMicrophone();
    else if (!devices.mayOpenMicrophone()) microphoneProblem = "no_certificate";
    update();
  };

  /**
   * Listen for the wake word without a touch: after the page was loaded, when it
   * is seen again, and when home is back. Only where the browser then asks the
   * person nothing. Else it waits for a touch.
   */
  const startByItself = async () => {
    if (isClosed || !isWakeWordOn || !isConnected || !isVisible()) return;
    // Nobody listens while a recording is paused. Its end comes back here.
    if (recording?.isPaused) return;
    const look = ++looks;
    const isAtHand =
      call !== undefined || recording !== undefined || hasMicrophone();
    // Without a certificate nobody is asked, and the person is told why.
    if (!isAtHand && devices.mayOpenMicrophone()) {
      isStarted = false;
      const isAllowed = await devices.isMicrophoneAllowed();
      // A touch was sooner, or it is not wanted any more.
      if (look !== looks || isStarted || isClosed) return;
      if (!isAllowed) {
        needsTouch = true;
        update();
        return;
      }
    }
    isStarted = true;
    openSound();
  };

  const tryAgain = () => {
    if (call === undefined && !isWakeWordOn) return;
    isStarted = true;
    // Safari can leave one that was interrupted silent for good.
    if (hasNoSound) closeOutput();
    openSound();
  };

  /** Let go of the sound, once nothing wants it. */
  const releaseSound = () => {
    if (isWanted()) return;
    clearTimeout(playingCheck);
    playingCheck = undefined;
    // What the assistant was saying stops now, not once home has heard of it.
    leaveCore();
    releaseMicrophone();
  };

  const releaseMicrophone = () => {
    if (!keepsMicrophone || !hasMicrophone()) closeMicrophone();
  };

  const callOver = () => {
    if (call === undefined) return;
    call = undefined;
    releaseSound();
    update();
  };

  /** A conversation that is no call is over, or home answered its end. */
  const turnOver = () => {
    isTurnMuted = false;
    isEnding = false;
    checkPlaying();
    update();
  };

  const onDisconnected = () => {
    isConnected = false;
    isTurnMuted = false;
    isSpokenOpen = false;
    isConversing = false;
    isEnding = false;
    looks++;
    callOver();
    releaseSound();
    update();
  };

  const pauseRecording = () => {
    if (!recording || recording.isPaused) return;
    recording.isPaused = true;
    if (hearing === "recording") stopListening();
    if (!isAnswerLate()) {
      releaseSound();
      // Also when the wake word wants it after this: now nobody listens.
      if (call === undefined) releaseMicrophone();
    }
    update();
  };

  const endRecording = () => {
    if (!recording) return;
    recording = undefined;
    forgetLateAnswer();
    // Also with nothing else to hear: the take ends before the way to the core.
    if (hearing === "recording") stopListening();
    releaseSound();
    update();
    // A pause may have left the wake word without a microphone.
    void startByItself();
  };

  const forgetLateAnswer = () => {
    lateOpening = undefined;
    isAllowedLate = false;
  };

  /** Once the page is seen: until then nothing may open the microphone again. */
  const tellAllowedLate = () => {
    if (!isAllowedLate || !isVisible() || !recording?.isPaused) return;
    forgetLateAnswer();
    recording.events.onAllowed();
  };

  const send: Bridge["send"] = (type, body, options) => {
    if (type === "call.mute" && call !== undefined) {
      isMuted = (body as Messages["call.mute"]).muted;
      applyHearing();
      const id = tellMute(hearing !== "call");
      update();
      return id;
    }
    if (type === "call.mute") {
      isTurnMuted = (body as Messages["call.mute"]).muted;
      // Before the message, so that the silence ends the turn at home.
      update();
    }
    if (type === "call.end" && hearing === "call") stopListening();
    const id = bridge.send(type, body, options);
    if (type === "call.start") {
      call = id;
      isMuted = false;
      isMutedAtHome = false;
      isTurnMuted = false;
      isEnding = false;
      isStarted = true;
      openSound();
    }
    if (type === "call.end") {
      isTurnMuted = false;
      isSpokenOpen = false;
      // The microphone stays, and the assistant stops at once.
      if (wantsWakeWord() && !isRecording()) {
        isEnding = true;
        leaveCore();
      }
      callOver();
      update();
    }
    return id;
  };

  /** The page went out of view or came back, or its place became sure or unsure. */
  const onVisibility = () => {
    if (isVisible() === wasVisible) return;
    wasVisible = !wasVisible;
    if (!wasVisible) {
      // A look that is under way must not open it on a page out of view.
      looks++;
      const paused = isRecording() ? recording : undefined;
      pauseRecording();
      if (recording && isAnswerLate()) lateOpening = openings;
      // What the assistant says goes on: only the microphone is let go of.
      closeMicrophone();
      update();
      paused?.events.onPaused();
      return;
    }
    if (call !== undefined) openSound();
    else {
      if (output) openOutput();
      void startByItself();
    }
    tellAllowedLate();
  };
  page.addEventListener("visibilitychange", onVisibility);

  const stops = [
    place.subscribe(onVisibility),
    core.onRecorded((recorded) => {
      // One of an earlier recording can still be on its way.
      if (hearing !== "recording" || recorded.recordingNumber !== listening) {
        return;
      }
      recording?.events.onRecorded(recorded);
    }),
    bridge.on("voice.text", ({ from }) => {
      if (from === "heard") isSpokenOpen = true;
    }),
    bridge.on("voice.state", ({ state }) => {
      // A ring is no conversation.
      const isNow = state !== "idle" && state !== "ringing";
      if (isNow === isConversing) return;
      isConversing = isNow;
      update();
    }),
    bridge.on("voice.closed", (_, { re }) => {
      isSpokenOpen = false;
      // A device that was woken meanwhile gets its state again after this.
      isConversing = false;
      if (re !== undefined && re === call) callOver();
      // A typed turn in a call that ends is no end of the call.
      else if (call === undefined) turnOver();
    }),
    bridge.on("permission.denied", (_, { re }) => {
      if (re !== undefined && re === call) callOver();
      else if (isEnding) turnOver();
    }),
    // The call is lost with its connection.
    bridge.on("session.connect_failed", onDisconnected),
    bridge.on("session.welcome", ({ device }) => {
      callOver();
      if (device === undefined) onDisconnected();
      else isConnected = true;
      isTurnMuted = false;
      isSpokenOpen = false;
      isConversing = false;
      isEnding = false;
      // The core listens on one connection only: this one needs it anew.
      if (hearing === "wake_word") stopListening();
      // Home has those of the hello now.
      toldCapabilities = capabilities;
      update();
      void startByItself();
    }),
    // At the end of the set-up no other welcome comes.
    bridge.on("signin.granted", () => {
      isConnected = true;
      update();
      void startByItself();
    }),
    ringPlayer.subscribe(update),
  ];

  return {
    bridge: { ...bridge, send },
    problem,
    wakeWordProblem,
    hearsWakeWord,
    isInUse,
    subscribe(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    setWakeWord(isOn, isTouched) {
      if (isClosed || isOn === isWakeWordOn) return;
      // Nobody hears the person any more, so their conversation is over too.
      if (!isOn && isSpokenOpen && call === undefined) send("call.end", {});
      isWakeWordOn = isOn;
      looks++;
      if (isOn) {
        if (isTouched && isConnected) tryAgain();
        else void startByItself();
        return;
      }
      isStarted = false;
      needsTouch = false;
      isEnding = false;
      releaseSound();
      // Also where one is kept after a call: the person wants nobody to listen.
      if (!isWanted()) closeMicrophone();
      update();
    },
    takeTouch() {
      if (!isClosed) openOutput();
    },
    tryAgain,
    startTake(kind, events) {
      if (isClosed) return;
      if (!isVisible()) {
        recording = { kind, events, isPaused: true };
        update();
        return events.onPaused();
      }
      // Known at once, so that nothing else is told as what is wrong.
      if (!devices.mayOpenMicrophone()) {
        return events.onFailed("no_certificate");
      }
      // What was wrong before, such as in the call, is tried anew.
      if (!isRecording() && microphoneProblem) closeMicrophone();
      recording = { kind, events, isPaused: false };
      forgetLateAnswer();
      isStarted = true;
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
      followTouches(false);
      isWakeWordOn = false;
      call = undefined;
      recording = undefined;
      closeMicrophone();
      closeOutput();
      listeners.clear();
    },
  };
}
