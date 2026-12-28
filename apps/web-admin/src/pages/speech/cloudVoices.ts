// The companies whose voices run in the cloud, and the voice list that waits for them.

import type { CloudVoiceState } from "@heem/bridge";
import { askInBackground } from "@heem/screens/waits";
import { useCallback, useEffect, useState } from "react";
import type { SpeechApi, SpeechVoice, VoiceList } from "./api";

/** A company whose voices run in the cloud, as `speech.list_voices` reports it. */
export type CloudCompany = {
  providerName: string;
  /** The name its key has in the vault. */
  keySecretName: string;
  state: CloudVoiceState;
};

/** A company that can write down what is said to an assistant. */
export type TranscriptionCompany = {
  providerName: string;
  keySecretName: string;
  hasKey: boolean;
};

const COMPANY_TITLES: Record<string, string> = {
  elevenlabs: "ElevenLabs",
  cartesia: "Cartesia",
};

export const companyTitle = (providerName: string) =>
  providerName === "deepgram"
    ? "Deepgram"
    : (COMPANY_TITLES[providerName] ?? providerName);

/** The company of a voice such as `elevenlabs:abc`; none for a voice on this server. */
export function companyOfVoice(voiceId: string): string | undefined {
  const providerName = voiceId.split(":")[0] ?? "";
  return voiceId.includes(":") && providerName in COMPANY_TITLES
    ? providerName
    : undefined;
}

/** Why the chosen cloud voice does not speak now; none when it does, or may. */
export function whyNotSpeaking(
  voiceId: string,
  voices: readonly SpeechVoice[],
  companies: readonly CloudCompany[],
): string | undefined {
  const providerName = companyOfVoice(voiceId);
  const company = companies.find((one) => one.providerName === providerName);
  if (!company) return undefined;
  const title = companyTitle(company.providerName);
  const instead = "The server's own voice speaks instead.";
  switch (company.state) {
    case "loading":
      return undefined;
    case "not_set_up":
      return `${title} has no key. ${instead}`;
    case "key_refused":
      return `${title} refuses the key. ${instead}`;
    case "unreachable":
      return `${title} cannot be reached now. ${instead}`;
    case "ready":
      return voices.some((one) => one.voiceId === voiceId)
        ? undefined
        : `${title} no longer has this voice. ${instead}`;
  }
}

/** How soon the list is asked for again while a company is still answering. */
const ASK_AGAIN_MS = 1000;

const EMPTY: VoiceList = { voices: [], companies: [], writers: [] };

/**
 * The voices and the cloud companies. The server answers at once; while it still
 * waits for a company the list is asked for again. `off` asks for nothing.
 */
export function useVoiceList(speechApi: SpeechApi, off = false) {
  const [list, setList] = useState<VoiceList>(EMPTY);
  const [problem, setProblem] = useState("");

  const reload = useCallback(async () => {
    try {
      setList({ ...(await speechApi.voiceList()) });
      setProblem("");
    } catch (error) {
      setProblem(error instanceof Error ? error.message : String(error));
      // A new list too, so what is loading is asked for again.
      setList((now) => ({
        ...now,
        parakeet: now.parakeet && { ...now.parakeet },
      }));
    }
  }, [speechApi]);

  useEffect(() => {
    if (!off) reload();
  }, [off, reload]);

  // Each answer is a new list, so this runs after each until none is loading.
  useEffect(() => {
    if (!list.companies.some((one) => one.state === "loading")) return;
    const timer = setTimeout(() => askInBackground(reload), ASK_AGAIN_MS);
    return () => clearTimeout(timer);
  }, [list, reload]);

  return { ...list, problem, reload };
}
