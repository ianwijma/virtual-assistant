// The speech models that are not on the server yet, as the Speech page offers
// them (decision 1876): a missing voice in the voice selector, the others on
// the speech to text row. One download takes every missing model.

import type { Bridge, ModelState, ParakeetState } from "@heem/bridge";
import { askInBackground } from "@heem/screens/waits";
import { useEffect, useState } from "react";
import { formatSize, licenceLabel } from "../../models/ModelRows";
import {
  askModels,
  unlessLost,
  useModelStates,
} from "../../models/modelStates";
import type { SpeechVoice } from "./api";
import type { SelectorVoice } from "./VoiceSelector";

/**
 * The voices of the model catalogue (crates/voice/models.toml), by
 * `model_key`: a model state does not say which voice it holds.
 */
const CATALOGUE_VOICES: Record<
  string,
  { voiceId: string; name: string; language: string }
> = {
  "piper-en-us-ljspeech-medium": {
    voiceId: "en_US-ljspeech-medium",
    name: "ljspeech",
    language: "en",
  },
};

/**
 * The rows of the voice selector: the voices the server lists, and the
 * catalogue's voices that still need their download. The state of the model
 * counts: the server also lists a voice of which only some files are there.
 */
export function selectorVoices(
  models: readonly ModelState[],
  listed: readonly SpeechVoice[],
): SelectorVoice[] {
  const offered = offeredVoices(models, listed);
  return [
    ...listed.filter(
      (one) => !offered.some((voice) => voice.voiceId === one.voiceId),
    ),
    ...offered,
  ];
}

/** The catalogue voices that are not installed, or not listed yet. */
function offeredVoices(
  models: readonly ModelState[],
  listed: readonly SpeechVoice[],
): SelectorVoice[] {
  return models.flatMap((model) => {
    const voice = CATALOGUE_VOICES[model.model_key];
    if (!voice) return [];
    const { stage } = model;
    if (
      stage.type === "installed" &&
      listed.some((one) => one.voiceId === voice.voiceId)
    ) {
      return [];
    }
    const size = formatSize(model.byte_count);
    const installed = stage.type === "installed";
    return [
      {
        ...voice,
        // The server's own voices: the provider it lists them under.
        providerName: "local",
        installed,
        detail: installed
          ? undefined
          : `${licenceLabel(model.licence_name)} · ${size}`,
        download: installed
          ? undefined
          : stage.type === "downloading"
            ? { state: "downloading" as const, percent: stage.percent }
            : { state: "available" as const, size },
      },
    ];
  });
}

/** The `model_key` of Parakeet in the model catalogue. */
const PARAKEET_MODEL = "parakeet-tdt-0.6b-v3-int8";

/** How often, and how many times, the voice list is asked for a new voice. */
const LIST_AGAIN_MS = 1000;
const LIST_AGAIN_TIMES = 10;

/**
 * The models of the server and their download. The voice list is asked for again
 * once a downloaded voice should be in it, and while the server loads Parakeet.
 */
export function useSpeechModels(
  bridge: Bridge | undefined,
  {
    voices,
    parakeet,
    reload: reloadVoices,
  }: {
    voices: readonly SpeechVoice[];
    parakeet?: ParakeetState;
    reload: () => Promise<void>;
  },
) {
  const { models, problem } = useModelStates(bridge);
  const isParakeetInstalled =
    models?.some(
      (one) =>
        one.model_key === PARAKEET_MODEL && one.stage.type === "installed",
    ) ?? false;
  // Each answer brings a new state, so this runs after each until it is loaded or failed.
  useEffect(() => {
    if (!isParakeetInstalled || parakeet?.type !== "not_ready") return;
    const timer = setTimeout(
      () => askInBackground(reloadVoices),
      LIST_AGAIN_MS,
    );
    return () => clearTimeout(timer);
  }, [isParakeetInstalled, parakeet, reloadVoices]);
  const [requesting, setRequesting] = useState(false);
  const [requestProblem, setRequestProblem] = useState("");

  const downloading =
    models?.some((one) => one.stage.type === "downloading") ?? false;
  // The server lists a new voice only when the whole run has ended, a moment
  // after its last state: ask until it is there.
  const awaited =
    !downloading &&
    offeredVoices(models ?? [], voices).some((voice) => voice.installed);
  const [attempt, setAttempt] = useState({ asked: 0 });
  // A list asked for on a lost connection is never answered: start again when
  // the connection is back.
  useEffect(() => {
    if (!bridge) return;
    // A message kept from before is handed over inside `on`: not a new welcome.
    let armed = false;
    const stop = bridge.on("session.welcome", () => {
      if (armed) setAttempt({ asked: 0 });
    });
    armed = true;
    return stop;
  }, [bridge]);
  // Fresh states show that the connection works: an old request's error goes.
  useEffect(() => {
    if (models) setRequestProblem("");
  }, [models]);
  useEffect(() => {
    const { asked } = attempt;
    if (!awaited) {
      if (asked > 0) setAttempt({ asked: 0 });
      return;
    }
    if (asked >= LIST_AGAIN_TIMES) return;
    let current = true;
    const timer = setTimeout(
      () => {
        askInBackground(reloadVoices).finally(() => {
          if (current) setAttempt({ asked: asked + 1 });
        });
      },
      asked === 0 ? 0 : LIST_AGAIN_MS,
    );
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [awaited, attempt, reloadVoices]);

  /** Downloads every model that is missing; also the Retry. */
  const download = async () => {
    if (!bridge) return;
    setRequesting(true);
    setRequestProblem("");
    try {
      await unlessLost(bridge, () => askModels(bridge, "models.download"));
    } catch (error) {
      setRequestProblem(error instanceof Error ? error.message : String(error));
    } finally {
      setRequesting(false);
    }
  };

  /** Asks for the models again: another choice for speech to text needs others. */
  const reload = () => {
    if (!bridge) return;
    void askInBackground(() => askModels(bridge, "models.list"));
  };

  return {
    reload,
    models: models ?? [],
    downloading,
    requesting,
    problem: requestProblem || problem,
    download,
  };
}
