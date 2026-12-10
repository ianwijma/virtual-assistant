import { Cloud, Lightning, Waveform } from "@heem/assets/icons";
import type { Favourite } from "@heem/bridge";
import {
  Selector,
  type SelectorEntryKey,
  type SelectorProvider,
} from "@heem/ui";
import { type ReactNode, useState } from "react";
import {
  LANGUAGES,
  type SpeechApi,
  type SpeechVoice,
  TEXT_TO_SPEECH,
} from "./api";
import { sameFavourite, voiceFavourite } from "./favourites";

/** What the preview says until the admin writes another sentence. */
export const PREVIEW_SENTENCE = "Hello, this is how I sound.";

/** How each voice provider looks in the selector; one the list does not know gets a cloud. */
const PROVIDER_LOOKS: Record<string, { mark: ReactNode; where: string }> = {
  piper: { mark: <Waveform />, where: "Runs on this server" },
  kokoro: { mark: <Lightning />, where: "Runs on this server" },
};
const CLOUD_LOOK = { mark: <Cloud />, where: "Cloud, needs a key" };

const languageTitle = (language: string) =>
  LANGUAGES.find((one) => one.value === language)?.title ?? language;

/** The voices as the selector's providers: one provider for each text-to-speech provider that has voices. */
function voiceProviders(voices: readonly SpeechVoice[]): SelectorProvider[] {
  const providerNames = [...new Set(voices.map((one) => one.providerName))];
  return providerNames.map((providerName) => {
    const look = PROVIDER_LOOKS[providerName] ?? CLOUD_LOOK;
    return {
      id: providerName,
      name:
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
            description: languageTitle(voice.language),
          })),
      },
    };
  });
}

export type VoiceSelectorProps = {
  speechApi: SpeechApi;
  voices: readonly SpeechVoice[];
  /** The chosen voice; none shows "Choose a voice". */
  voiceId: string | null;
  /** The language the preview speaks. */
  language: string;
  favourites: readonly Favourite[];
  onFavouriteChange: (favourite: Favourite, on: boolean) => void;
  onChoose: (voice: SpeechVoice) => void;
  label?: string;
};

/** The voice selector of the assistant's page and the Speech page. No download control until the server offers one (decision 1356). */
export function VoiceSelector(props: VoiceSelectorProps) {
  const { speechApi, voices, voiceId, language, favourites } = props;
  const [sentence, setSentence] = useState(PREVIEW_SENTENCE);
  const [problem, setProblem] = useState("");
  const providers = voiceProviders(voices);
  const chosenVoice = voices.find((one) => one.voiceId === voiceId);
  // A stored voice the server does not list stays visible, as it is.
  const chosen: SelectorEntryKey | undefined = voiceId
    ? { providerId: chosenVoice?.providerName ?? "", entryId: voiceId }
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
        label={props.label ?? "Voice"}
        title="Choose a voice"
        entryNoun={{ one: "voice", other: "voices" }}
        providers={providers}
        chosen={chosen}
        favourites={starred}
        previewSentence={sentence}
        previewSentenceDefault={PREVIEW_SENTENCE}
        onPreviewSentenceChange={setSentence}
        onChoose={(entry) => {
          const voice = voices.find((one) => one.voiceId === entry.entryId);
          if (voice) props.onChoose(voice);
        }}
        onFavouriteToggle={(entry, on) =>
          props.onFavouriteChange(voiceFavourite(entry.entryId), on)
        }
        onPreviewStart={(entry) => {
          setProblem("");
          speechApi
            .testVoice(
              {
                textToSpeech: entry.providerId,
                voice: entry.entryId,
                language,
              },
              sentence,
            )
            .catch((error) =>
              setProblem(
                error instanceof Error ? error.message : String(error),
              ),
            );
        }}
      />
      {problem ? (
        <span className="type-caption text-danger">{problem}</span>
      ) : null}
    </div>
  );
}
