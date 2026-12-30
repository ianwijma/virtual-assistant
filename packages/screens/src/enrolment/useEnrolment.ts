// The flow of the voice enrolment screens: reads what is recorded, runs the
// takes through the recorder, sends them and works out which screen shows.
// The reducer is pure; the hook wires it to the bridge and the recorder.

import type { Bridge, DeviceEnrolment, EnrolmentState } from "@heem/bridge";
import {
  useCallback,
  useEffect,
  useMemo,
  useReducer,
  useRef,
  useState,
} from "react";
import {
  dotsFor,
  figureFor,
  firstAssistantName,
  firstWakeWordAssistantName,
  type PlannedTake,
  pageScreen,
  promptFor,
  quietNames,
  type RecordedPlannedTake,
  type RecordedTake,
  type RecordingMode,
  reconcileTakes,
  stripFor,
  submitBody,
  takesToRecord,
  wakeWordNames,
} from "./plan";
import type { EnrolmentRecorder, RecorderFailure } from "./recorder";
import type { EnrolmentActions, EnrolmentScreen } from "./screen";

/** Where a run began, and so where Stop goes back to. */
type Origin = "page" | "record_again";

export type RecordingPhase = {
  name: "recording";
  origin: Origin;
  mode: RecordingMode;
  takes: PlannedTake[];
  /** The take that runs, from 0. */
  index: number;
  recorded: RecordedPlannedTake[];
  paused: boolean;
  confirmStop: boolean;
  /** Counts the starts of the same take, so the recorder is asked again. */
  run: number;
};

export type Phase =
  | { name: "page"; confirmDelete: boolean }
  | { name: "record_again" }
  | RecordingPhase
  | {
      name: "microphone_failed";
      reason: RecorderFailure;
      resume: RecordingPhase;
    }
  | {
      name: "very_quiet";
      origin: Origin;
      mode: RecordingMode;
      takes: PlannedTake[];
      recorded: RecordedPlannedTake[];
    }
  | {
      name: "sending";
      origin: Origin;
      mode: RecordingMode;
      takes: PlannedTake[];
      recorded: RecordedPlannedTake[];
      attempt: number;
    }
  | { name: "done"; takes: PlannedTake[] }
  | {
      name: "not_saved";
      why: "connection_lost" | "refused";
      origin: Origin;
      mode: RecordingMode;
      takes: PlannedTake[];
      recorded: RecordedPlannedTake[];
      attempt: number;
    };

export type EnrolmentModel = {
  /** What the core's copy says; undefined until the first answer. */
  voice: EnrolmentState | undefined;
  phase: Phase;
  /** Screen 18: "Your voice is deleted." shows on the start page. */
  deletedBanner: boolean;
  /**
   * After Delete: waiting for the core's answer, or refused (screen 14 shows
   * "Your voice was not deleted. Try again.").
   */
  deleting: "waiting" | "refused" | undefined;
};

export type EnrolmentEvent =
  | { type: "voice"; voice: EnrolmentState }
  | { type: "start"; mode: RecordingMode; takes: PlannedTake[]; origin: Origin }
  | { type: "take"; take: RecordedTake }
  | { type: "failed"; reason: RecorderFailure }
  /** The microphone that was not allowed is, after all. */
  | { type: "allowed" }
  | { type: "pause" }
  | { type: "continue" }
  | { type: "start_again" }
  | { type: "ask_stop" }
  | { type: "keep_recording" }
  | { type: "stop" }
  | { type: "send_anyway" }
  | { type: "try_again" }
  | { type: "sent" }
  | { type: "refused" }
  | { type: "connection_lost" }
  | { type: "finish_done" }
  | { type: "record_again" }
  | { type: "ask_delete" }
  | { type: "keep_voice" }
  | { type: "delete_voice" }
  | { type: "banner_gone" }
  | { type: "back" };

export const initialModel: EnrolmentModel = {
  voice: undefined,
  phase: { name: "page", confirmDelete: false },
  deletedBanner: false,
  deleting: undefined,
};

const pageAfterRun = (origin: Origin): Phase =>
  origin === "page"
    ? { name: "page", confirmDelete: false }
    : { name: "record_again" };

function restart(phase: RecordingPhase): RecordingPhase {
  return {
    ...phase,
    index: 0,
    recorded: [],
    paused: false,
    confirmStop: false,
    run: phase.run + 1,
  };
}

/** After the last take: weak ones are shown first, else everything is sent. */
function afterLastTake(
  phase: RecordingPhase,
  recorded: RecordedPlannedTake[],
): Phase {
  const { origin, mode, takes } = phase;
  return recorded.some(({ recording }) => recording.veryQuiet)
    ? { name: "very_quiet", origin, mode, takes, recorded }
    : { name: "sending", origin, mode, takes, recorded, attempt: 0 };
}

export function enrolmentReducer(
  model: EnrolmentModel,
  event: EnrolmentEvent,
): EnrolmentModel {
  const { phase } = model;
  const to = (next: Phase): EnrolmentModel => ({ ...model, phase: next });
  switch (event.type) {
    case "voice":
      // No voice any more while a delete waits: it went through.
      return model.deleting === "waiting" &&
        event.voice.recorded_since === undefined
        ? {
            ...model,
            voice: event.voice,
            deleting: undefined,
            deletedBanner: true,
          }
        : { ...model, voice: event.voice };
    case "start":
      if (event.takes.length === 0) return model;
      return {
        ...model,
        deletedBanner: false,
        deleting: undefined,
        phase: {
          name: "recording",
          origin: event.origin,
          mode: event.mode,
          takes: event.takes,
          index: 0,
          recorded: [],
          paused: false,
          confirmStop: false,
          run: 0,
        },
      };
    case "take": {
      if (phase.name !== "recording" || phase.paused || phase.confirmStop)
        return model;
      const recorded = [
        ...phase.recorded,
        { take: phase.takes[phase.index], recording: event.take },
      ];
      if (phase.index + 1 < phase.takes.length) {
        return to({ ...phase, index: phase.index + 1, recorded });
      }
      return to(afterLastTake(phase, recorded));
    }
    case "failed":
      if (phase.name !== "recording") return model;
      return to({
        name: "microphone_failed",
        reason: event.reason,
        resume: phase,
      });
    case "allowed":
      return phase.name === "microphone_failed"
        ? enrolmentReducer(model, { type: "try_again" })
        : model;
    case "pause":
      return phase.name === "recording"
        ? to({ ...phase, paused: true })
        : model;
    case "continue":
      return phase.name === "recording" && phase.paused
        ? to({ ...phase, paused: false, run: phase.run + 1 })
        : model;
    case "start_again":
      if (phase.name === "recording") return to(restart(phase));
      if (phase.name === "very_quiet") {
        return to(
          restart({
            name: "recording",
            origin: phase.origin,
            mode: phase.mode,
            takes: phase.takes,
            index: 0,
            recorded: [],
            paused: false,
            confirmStop: false,
            run: 0,
          }),
        );
      }
      return model;
    case "ask_stop":
      return phase.name === "recording"
        ? to({ ...phase, confirmStop: true })
        : model;
    case "keep_recording":
      return phase.name === "recording" && phase.confirmStop
        ? to({ ...phase, confirmStop: false, run: phase.run + 1 })
        : model;
    case "stop":
      if (phase.name === "recording") return to(pageAfterRun(phase.origin));
      if (phase.name === "microphone_failed")
        return to(pageAfterRun(phase.resume.origin));
      if (phase.name === "very_quiet" || phase.name === "not_saved") {
        return to(pageAfterRun(phase.origin));
      }
      return model;
    case "send_anyway":
      return phase.name === "very_quiet"
        ? to({ ...phase, name: "sending", attempt: 0 })
        : model;
    case "try_again":
      if (phase.name === "microphone_failed") {
        return to({ ...phase.resume, run: phase.resume.run + 1 });
      }
      if (phase.name === "not_saved") {
        // The wake words may have changed meanwhile: take the new list.
        const planned = model.voice
          ? takesToRecord(model.voice, phase.mode)
          : phase.takes;
        if (planned.length === 0) return to(pageAfterRun(phase.origin));
        const { kept, missing } = reconcileTakes(planned, phase.recorded);
        if (missing.length === 0) {
          return to({
            ...phase,
            name: "sending",
            takes: planned,
            recorded: kept,
            attempt: phase.attempt + 1,
          });
        }
        return to({
          name: "recording",
          origin: phase.origin,
          mode: phase.mode,
          // The recorded takes first: Start again then records them all.
          takes: [...kept.map(({ take }) => take), ...missing],
          index: kept.length,
          recorded: kept,
          paused: false,
          confirmStop: false,
          run: 0,
        });
      }
      return model;
    case "sent":
      if (model.deleting === "waiting") {
        return { ...model, deleting: undefined, deletedBanner: true };
      }
      return phase.name === "sending"
        ? to({ name: "done", takes: phase.takes })
        : model;
    case "refused":
      if (model.deleting === "waiting")
        return { ...model, deleting: "refused" };
      return phase.name === "sending"
        ? to({ ...phase, name: "not_saved", why: "refused" })
        : model;
    case "connection_lost":
      return phase.name === "sending"
        ? to({ ...phase, name: "not_saved", why: "connection_lost" })
        : model;
    case "finish_done":
      return phase.name === "done"
        ? to({ name: "page", confirmDelete: false })
        : model;
    case "record_again":
      return phase.name === "page" ? to({ name: "record_again" }) : model;
    case "ask_delete":
      return phase.name === "page"
        ? {
            ...model,
            deleting: undefined,
            phase: { name: "page", confirmDelete: true },
          }
        : model;
    case "keep_voice":
      return phase.name === "page"
        ? to({ name: "page", confirmDelete: false })
        : model;
    case "delete_voice":
      return phase.name === "page" && model.deleting !== "waiting"
        ? {
            ...model,
            deleting: "waiting",
            phase: { name: "page", confirmDelete: false },
          }
        : model;
    case "banner_gone":
      return { ...model, deletedBanner: false };
    case "back":
      switch (phase.name) {
        case "recording":
          return phase.confirmStop
            ? model
            : to({ ...phase, confirmStop: true });
        case "microphone_failed":
        case "very_quiet":
        case "not_saved":
          return enrolmentReducer(model, { type: "stop" });
        case "record_again":
          return to({ name: "page", confirmDelete: false });
        case "done":
          return enrolmentReducer(model, { type: "finish_done" });
        default:
          return model;
      }
  }
}

/** Which screen the model shows; undefined until the first state arrived. */
export function screenOf(model: EnrolmentModel): EnrolmentScreen | undefined {
  const { voice, phase } = model;
  if (!voice) return undefined;
  switch (phase.name) {
    case "page": {
      const page = pageScreen(voice);
      if (model.deletedBanner || page === "start") {
        return {
          kind: "start",
          wakeWords: wakeWordNames(voice, "all"),
          deleted: model.deletedBanner,
        };
      }
      if (page === "new_wake_word") {
        return {
          kind: "new_wake_word",
          wakeWords: wakeWordNames(voice, "missing"),
        };
      }
      return {
        kind: "recorded",
        since: voice.recorded_since ?? 0,
        assistantName: firstAssistantName(voice),
        confirmDelete: phase.confirmDelete,
        deleteRefused: model.deleting === "refused",
      };
    }
    case "record_again":
      return { kind: "record_again", wakeWords: wakeWordNames(voice, "all") };
    case "recording":
      return {
        kind: "recording",
        strip: stripFor(phase.takes, phase.index),
        prompt: promptFor(phase.takes, phase.index),
        dots: dotsFor(phase.takes, phase.index, phase.paused),
        figure: figureFor(phase.takes, phase.index, phase.paused),
        paused: phase.paused,
        confirmStop: phase.confirmStop,
      };
    case "microphone_failed":
      return {
        kind: "microphone_failed",
        reason: phase.reason,
        assistantName: firstAssistantName(voice),
      };
    case "very_quiet": {
      const quiet = quietNames(phase.recorded);
      return {
        kind: "very_quiet",
        quiet,
        fineCount: phase.recorded.length - quiet.length,
      };
    }
    case "sending":
      return {
        kind: "sending",
        assistantName: firstWakeWordAssistantName(phase.takes, voice),
      };
    case "done":
      return {
        kind: "done",
        assistantName: firstWakeWordAssistantName(phase.takes, voice),
      };
    case "not_saved":
      return { kind: "not_saved", why: phase.why };
  }
}

export type UseEnrolmentOptions = {
  bridge: Bridge;
  recorder: EnrolmentRecorder;
  /** Whether the core can be reached. Undefined counts as connected. */
  connected?: boolean;
  /** Opens the system's settings of this app (the phone, screen 4). */
  onOpenSystemSettings?: () => void;
  /** Opens the page that explains the certificate of home (a browser). */
  onShowCertificate?: () => void;
  /** Forces what Start records; else it follows the page that shows. */
  mode?: RecordingMode;
  /**
   * The first set-up: Start was pressed on its own pane, so the recording
   * begins as soon as the state has arrived.
   */
  startAtOnce?: boolean;
  /** "Done" on screen 12 was pressed: the voice is saved. */
  onDone?: () => void;
  /** A run was stopped, or left from a failure: nothing is kept. */
  onStopped?: () => void;
  /** False while the page is hidden: a running recording is stopped then. */
  active?: boolean;
};

export type UseEnrolment = {
  /** Undefined until the first state arrived: the area draws nothing. */
  screen: EnrolmentScreen | undefined;
  actions: EnrolmentActions;
  /** The sound level now, in dBFS (silent is -90). */
  levelDbfs: number;
};

/** How long "Your voice is deleted." stays. */
const bannerMilliseconds = 4000;

/** How long sending waits for an answer before the voice counts as not saved. */
const sendLimitMilliseconds = 30_000;

/** The level while nothing is heard, in dBFS. */
const silentDbfs = -90;

export function useEnrolment(options: UseEnrolmentOptions): UseEnrolment {
  const { bridge, recorder, onOpenSystemSettings, onShowCertificate } = options;
  const connected = options.connected ?? true;
  const onDoneRef = useRef(options.onDone);
  onDoneRef.current = options.onDone;
  const onStoppedRef = useRef(options.onStopped);
  onStoppedRef.current = options.onStopped;
  const [model, dispatch] = useReducer(enrolmentReducer, initialModel);
  const [levelDbfs, setLevelDbfs] = useState(silentDbfs);
  const modelRef = useRef(model);
  modelRef.current = model;
  // Whether the running take has ended by itself. Only a take that is still
  // running is dropped with a pause, which also ends the recorder's run.
  const takeEndedRef = useRef(false);
  const { phase } = model;

  // What is recorded: read from the core's copy, again when it changes.
  useEffect(() => {
    let live = true;
    const read = () => {
      bridge
        .request("device_copy.enrolment_read", {})
        .then((envelope) => {
          if (!live || envelope.type !== "device_copy.enrolment") return;
          const { state } = envelope.body as DeviceEnrolment;
          if (state) dispatch({ type: "voice", voice: state });
        })
        .catch(() => {});
    };
    read();
    const stop = bridge.on("device_copy.enrolment_changed", read);
    return () => {
      live = false;
      stop();
    };
  }, [bridge]);

  // What the recorder and the server say.
  useEffect(() => {
    const stops = [
      recorder.onLevel(setLevelDbfs),
      recorder.onTake((take) => {
        takeEndedRef.current = true;
        dispatch({ type: "take", take });
      }),
      recorder.onFailed((reason) => dispatch({ type: "failed", reason })),
      recorder.onPaused?.(() => dispatch({ type: "pause" })),
      recorder.onAllowed?.(() => dispatch({ type: "allowed" })),
      bridge.on("enrolment.done", () => dispatch({ type: "sent" })),
      bridge.on("enrolment.refused", () => dispatch({ type: "refused" })),
    ];
    return () => {
      for (const stop of stops) stop?.();
    };
  }, [bridge, recorder]);

  // One take runs while the recording shows and neither paused nor asked to stop.
  const running =
    phase.name === "recording" && !phase.paused && !phase.confirmStop;
  const runningTake =
    phase.name === "recording" ? phase.takes[phase.index] : undefined;
  const runKey =
    phase.name === "recording" ? `${phase.index}:${phase.run}` : "";
  const takeKind = runningTake?.kind;
  useEffect(() => {
    if (!running || !takeKind) return;
    takeEndedRef.current = false;
    void recorder.start(takeKind);
    return () => {
      if (!takeEndedRef.current) recorder.pause();
      setLevelDbfs(silentDbfs);
    };
  }, [running, runKey, takeKind, recorder]);

  // The run is over when the recording or its microphone screen is left.
  const inRun =
    phase.name === "recording" || phase.name === "microphone_failed";
  useEffect(() => {
    if (!inRun) return;
    return () => {
      void recorder.finish();
    };
  }, [inRun, recorder]);

  // A page that is hidden must not keep the microphone: the run is stopped
  // the same way as Stop does it (the recorder cancels, and finishes when
  // the recording screen is left).
  const pageActive = options.active ?? true;
  useEffect(() => {
    if (pageActive || !inRun) return;
    recorder.cancel();
    dispatch({ type: "stop" });
  }, [pageActive, inRun, recorder]);

  // Sending: the same recordings go out again on each attempt.
  const sendKey = phase.name === "sending" ? phase.attempt : -1;
  const sentRecordings = phase.name === "sending" ? phase.recorded : undefined;
  useEffect(() => {
    if (sendKey < 0 || !sentRecordings) return;
    if (!connected) {
      dispatch({ type: "connection_lost" });
      return;
    }
    bridge.send("enrolment.submit", submitBody(sentRecordings));
    // A dropped message must not leave the screen waiting for ever.
    const timer = setTimeout(
      () => dispatch({ type: "connection_lost" }),
      sendLimitMilliseconds,
    );
    return () => clearTimeout(timer);
  }, [sendKey, connected, bridge]);

  // A delete that gets no answer is refused after the same limit. The timer
  // is cleared when the answer comes or the page is left.
  const waitingDelete = model.deleting === "waiting";
  useEffect(() => {
    if (!waitingDelete) return;
    const timer = setTimeout(
      () => dispatch({ type: "refused" }),
      sendLimitMilliseconds,
    );
    return () => clearTimeout(timer);
  }, [waitingDelete]);

  // "Your voice is deleted." goes by itself.
  useEffect(() => {
    if (!model.deletedBanner) return;
    const timer = setTimeout(
      () => dispatch({ type: "banner_gone" }),
      bannerMilliseconds,
    );
    return () => clearTimeout(timer);
  }, [model.deletedBanner]);

  const startRun = useCallback(
    (origin: Origin) => {
      const { voice, deletedBanner } = modelRef.current;
      if (!voice) return;
      const mode: RecordingMode =
        options.mode ??
        (origin === "page" &&
        !deletedBanner &&
        pageScreen(voice) === "new_wake_word"
          ? "missing"
          : "all");
      dispatch({
        type: "start",
        mode,
        takes: takesToRecord(voice, mode),
        origin,
      });
    },
    [options.mode],
  );

  // The first set-up: record at once, one time, when the state has arrived.
  const startedAtOnce = useRef(false);
  const hasVoiceState = model.voice !== undefined;
  useEffect(() => {
    if (!options.startAtOnce || !hasVoiceState || startedAtOnce.current) return;
    startedAtOnce.current = true;
    startRun("page");
  }, [options.startAtOnce, hasVoiceState, startRun]);

  const actions: EnrolmentActions = useMemo(
    () => ({
      start: () =>
        startRun(
          modelRef.current.phase.name === "record_again"
            ? "record_again"
            : "page",
        ),
      pause: () => {
        recorder.pause();
        dispatch({ type: "pause" });
      },
      continueRecording: () => dispatch({ type: "continue" }),
      startAgain: () => {
        // Not `cancel`: nothing else may hear the person in between.
        recorder.pause();
        dispatch({ type: "start_again" });
      },
      askStop: () => dispatch({ type: "ask_stop" }),
      keepRecording: () => dispatch({ type: "keep_recording" }),
      stop: () => {
        recorder.cancel();
        dispatch({ type: "stop" });
        onStoppedRef.current?.();
      },
      sendAnyway: () => dispatch({ type: "send_anyway" }),
      tryAgain: () => dispatch({ type: "try_again" }),
      finishDone: () => {
        dispatch({ type: "finish_done" });
        onDoneRef.current?.();
      },
      recordAgain: () => dispatch({ type: "record_again" }),
      askDelete: () => dispatch({ type: "ask_delete" }),
      keepVoice: () => dispatch({ type: "keep_voice" }),
      deleteVoice: () => {
        dispatch({ type: "delete_voice" });
        // Offline: nothing is sent, and the page says at once it did not work.
        if (!connected) {
          dispatch({ type: "refused" });
          return;
        }
        bridge.send("enrolment.delete", {});
      },
      openSystemSettings: () => onOpenSystemSettings?.(),
      showCertificate: () => onShowCertificate?.(),
      back: () => {
        const left = modelRef.current.phase.name;
        dispatch({ type: "back" });
        // These screens go back to the page: a run that is left.
        if (left === "done") onDoneRef.current?.();
        if (
          left === "microphone_failed" ||
          left === "very_quiet" ||
          left === "not_saved"
        ) {
          onStoppedRef.current?.();
        }
      },
    }),
    [
      bridge,
      recorder,
      connected,
      startRun,
      onOpenSystemSettings,
      onShowCertificate,
    ],
  );

  const screen = useMemo(() => screenOf(model), [model]);
  return { screen, actions, levelDbfs };
}
