import { Cloud, HardDrives, Lightning, Waveform } from "@heem/assets/icons";
import type { ElevenLabsVoice, Favourite } from "@heem/bridge";
import {
  Selector,
  type SelectorDownload,
  type SelectorEntryKey,
  type SelectorProvider,
} from "@heem/ui";
import { type ReactNode, useEffect, useRef, useState } from "react";
import {
  LANGUAGES,
  type SpeechApi,
  type SpeechVoice,
  TEXT_TO_SPEECH,
} from "./api";
import {
  type CloudCompany,
  companyOfVoice,
  companyTitle,
  whyNotSpeaking,
} from "./cloudVoices";
import { sameFavourite, voiceFavourite } from "./favourites";
import { createPreviewPlayer } from "./previewPlayer";

/** What the preview says until the admin writes another sentence. */
export const PREVIEW_SENTENCE = "Hello, this is how I sound.";

/** How each voice provider looks in the selector; one the list does not know gets a cloud. */
const PROVIDER_LOOKS: Record<string, { mark: ReactNode; where: string }> = {
  piper: { mark: <Waveform />, where: "Runs on this server" },
  kokoro: { mark: <Lightning />, where: "Runs on this server" },
  // The server reports its own voices under `local`.
  local: { mark: <HardDrives />, where: "Runs on this server" },
};
const PROVIDER_NAMES: Record<string, string> = { local: "On this server" };
const CLOUD_LOOK = { mark: <Cloud />, where: "In the cloud" };

const languageTitle = (language: string) =>
  LANGUAGES.find((one) => one.value === language)?.title ?? language;

/** A voice of the selector; one that is not on the server yet offers its download. */
export type SelectorVoice = SpeechVoice & {
  /** The second line; left out, the language. */
  detail?: string;
  download?: SelectorDownload;
};

/** What a company without listed voices shows in their place. */
function withoutVoices({
  providerName,
  state,
}: CloudCompany): Partial<SelectorProvider> {
  const title = companyTitle(providerName);
  switch (state) {
    case "loading":
      return { entryList: { state: "loading" } };
    case "not_set_up":
      return {
        blocked: { reason: "Needs a key. Add it on the Speech page." },
      };
    case "key_refused":
      return {
        blocked: { reason: "The key is refused. Check it on the Speech page." },
      };
    case "unreachable":
      return { blocked: { reason: `${title} cannot be reached now.` } };
    case "ready":
      return { blocked: { reason: `${title} has no voices for this key.` } };
  }
}

/**
 * The voices as the selector's providers: one for each text-to-speech provider
 * that has voices, and then the cloud companies that have none now.
 */
function voiceProviders(
  voices: readonly SelectorVoice[],
  companies: readonly CloudCompany[],
): SelectorProvider[] {
  const providerNames = [...new Set(voices.map((one) => one.providerName))];
  const empty = companies
    .filter((one) => !providerNames.includes(one.providerName))
    .map((company) => ({
      id: company.providerName,
      name: companyTitle(company.providerName),
      description: CLOUD_LOOK.where,
      mark: CLOUD_LOOK.mark,
      ...withoutVoices(company),
    }));
  const filled = providerNames.map((providerName): SelectorProvider => {
    const look = PROVIDER_LOOKS[providerName] ?? CLOUD_LOOK;
    return {
      id: providerName,
      name:
        PROVIDER_NAMES[providerName] ??
        TEXT_TO_SPEECH.find((one) => one.value === providerName)?.title ??
        providerName,
      description: look.where,
      mark: look.mark,
      entryList: {
        state: "loaded",
        entries: voices
          .filter((voice) => voice.providerName === providerName)
          .map((voice) => ({
            id: voice.voiceId,
            name: voice.name,
            description: voice.detail ?? languageTitle(voice.language),
            download: voice.download,
          })),
      },
    };
  });
  return [...filled, ...empty];
}

export type VoiceSelectorProps = {
  speechApi: SpeechApi;
  voices: readonly SelectorVoice[];
  /** The companies that offer cloud voices, also those that cannot be used now. */
  companies: readonly CloudCompany[];
  /** Set where a missing voice can be downloaded: it starts the download. */
  onDownload?: () => void;
  /** The chosen voice; none shows "Choose a voice". */
  voiceId: string | null;
  /** The language the preview speaks. */
  language: string;
  /** How the preview speaks with a voice of ElevenLabs; none, as it does by itself. */
  elevenLabsVoice?: ElevenLabsVoice | null;
  favourites: readonly Favourite[];
  onFavouriteChange: (favourite: Favourite, on: boolean) => void;
  onChoose: (voice: SpeechVoice) => void;
  label?: string;
  /** Set when the voice list failed to load: the selector shows it with Try again. */
  listProblem?: string;
  onRetryList?: () => void;
};

/** Says that the text leaves the house, under a cloud voice (decision 2214). */
export function SentToLine({ company }: { company: string }) {
  return (
    <span className="type-caption text-text-2">
      Everything the assistant says with this voice is sent to{" "}
      {companyTitle(company)}.
    </span>
  );
}

/** The voice selector of the assistant's page and the Speech page. Only the Speech page offers a download. */
export function VoiceSelector(props: VoiceSelectorProps) {
  const { speechApi, voices, voiceId, language, favourites } = props;
  const [sentence, setSentence] = useState(PREVIEW_SENTENCE);
  const [problem, setProblem] = useState("");
  const [previewing, setPreviewing] = useState<SelectorEntryKey | undefined>();
  const [player] = useState(createPreviewPlayer);
  // Leaving the page stops the preview; a stopped one shows no problem.
  const current = useRef(true);
  // The number of the newest preview request; a stopped or replaced request
  // is forgotten: its late answer or error is ignored.
  const latest = useRef(0);
  useEffect(() => {
    current.current = true;
    return () => {
      current.current = false;
      player.stop();
    };
  }, [player]);
  const stopPreview = () => {
    latest.current += 1;
    player.stop();
    setPreviewing(undefined);
  };
  const providers: SelectorProvider[] = props.listProblem
    ? [
        {
          id: "voices",
          name: "Voices",
          mark: <Waveform />,
          entryList: { state: "failed", message: props.listProblem },
        },
      ]
    : voiceProviders(voices, props.companies);
  const chosenVoice = voices.find((one) => one.voiceId === voiceId);
  const chosenCompany = voiceId ? companyOfVoice(voiceId) : undefined;
  const notSpeaking = voiceId
    ? whyNotSpeaking(voiceId, voices, props.companies)
    : undefined;
  // A stored voice the server does not list stays visible, as it is.
  const chosen: SelectorEntryKey | undefined = voiceId
    ? {
        providerId: chosenVoice?.providerName ?? chosenCompany ?? "",
        entryId: voiceId,
      }
    : undefined;
  const starred: SelectorEntryKey[] = voices
    .filter((voice) =>
      favourites.some((one) =>
        sameFavourite(one, voiceFavourite(voice.voiceId)),
      ),
    )
    .map((voice) => ({
      providerId: voice.providerName,
      entryId: voice.voiceId,
    }));

  return (
    <div className="flex min-w-[0] flex-col gap-1">
      <Selector
        // The failed panel's stand-in provider goes away on a good answer; a new
        // selector starts on the first panel with the real providers.
        key={props.listProblem ? "failed" : "ready"}
        label={props.label ?? "Voice"}
        title="Choose a voice"
        entryNoun={{ one: "voice", other: "voices" }}
        providers={providers}
        onLoadEntries={
          props.onRetryList ? () => props.onRetryList?.() : undefined
        }
        chosen={chosen}
        favourites={starred}
        previewSentence={sentence}
        previewSentenceDefault={PREVIEW_SENTENCE}
        onPreviewSentenceChange={setSentence}
        onChoose={(entry) => {
          const voice = voices.find((one) => one.voiceId === entry.entryId);
          stopPreview();
          if (voice) props.onChoose(voice);
        }}
        onFavouriteToggle={(entry, on) =>
          props.onFavouriteChange(voiceFavourite(entry.entryId), on)
        }
        onDownloadStart={
          props.onDownload ? () => props.onDownload?.() : undefined
        }
        previewing={previewing}
        onPreviewStop={stopPreview}
        onClose={stopPreview}
        onPreviewStart={(entry) => {
          setProblem("");
          setPreviewing(entry);
          latest.current += 1;
          const mine = latest.current;
          player
            .start((signal) =>
              speechApi.testVoice(
                {
                  textToSpeech: entry.providerId,
                  voice: entry.entryId,
                  language,
                  elevenLabsVoice: props.elevenLabsVoice ?? undefined,
                },
                sentence,
                signal,
              ),
            )
            .catch((error) => {
              if (!current.current || latest.current !== mine) return;
              setProblem(
                error instanceof Error ? error.message : String(error),
              );
            })
            .finally(() => {
              if (latest.current === mine) setPreviewing(undefined);
            });
        }}
      />
      {chosenCompany ? <SentToLine company={chosenCompany} /> : null}
      {notSpeaking ? (
        <span className="type-caption text-danger">{notSpeaking}</span>
      ) : null}
      {problem ? (
        <span className="type-caption text-danger">{problem}</span>
      ) : null}
    </div>
  );
}
