import type { ElevenLabsVoice } from "@heem/bridge";
import { Select, SettingsField, SettingsLine, Slider } from "@heem/ui";

/**
 * The models of ElevenLabs. The server has the same list
 * (`ELEVENLABS_MODELS` in crates/voice/src/cloud/elevenlabs.rs).
 */
const MODELS = [
  {
    value: "eleven_v4_turbo",
    label: "v4 Turbo",
    hint: "Fast and lively. It can laugh, sigh and whisper.",
  },
  {
    value: "eleven_v4",
    label: "v4",
    hint: "The most lively, and it can laugh, sigh and whisper. Answers start about a second later, and it costs twice as much.",
  },
  {
    value: "eleven_multilingual_v2",
    label: "Multilingual v2",
    hint: "Calm and even. It costs twice as much as v4 Turbo.",
  },
  {
    value: "eleven_flash_v2_5",
    label: "Flash v2.5",
    hint: "Fast, but it sounds flatter.",
  },
];

/** What the server uses while nothing is chosen, and where the sliders start. */
const USUAL: ElevenLabsVoice = {
  model_name: "eleven_v4_turbo",
  stability_percent: 50,
  similarity_percent: 75,
};

export type ElevenLabsFieldsProps = {
  /** `null` while nothing is chosen. */
  voice: ElevenLabsVoice | null;
  saved: ElevenLabsVoice | null;
  onChange: (voice: ElevenLabsVoice) => void;
};

/** How an assistant with a voice of ElevenLabs speaks: the model, and how steady and close the voice is. */
export function ElevenLabsFields(props: ElevenLabsFieldsProps) {
  const voice = props.voice ?? USUAL;
  const saved = props.saved ?? USUAL;
  const change = (patch: Partial<ElevenLabsVoice>) =>
    props.onChange({ ...voice, ...patch });
  return (
    <>
      <SettingsLine>
        <Select
          label="Voice model"
          options={MODELS}
          value={voice.model_name}
          changed={voice.model_name !== saved.model_name}
          onValueChange={(model_name) => change({ model_name })}
          hint={MODELS.find((one) => one.value === voice.model_name)?.hint}
        />
      </SettingsLine>
      <SettingsLine>
        <SettingsField
          label="Stability"
          changed={voice.stability_percent !== saved.stability_percent}
        >
          <Slider
            aria-label="Stability"
            format={(percent) => `${percent}%`}
            value={voice.stability_percent}
            onValueChange={(stability_percent) => change({ stability_percent })}
          />
          <span className="type-label flex justify-between text-text-3">
            <span>More feeling</span>
            <span>Always the same</span>
          </span>
        </SettingsField>
      </SettingsLine>
      <SettingsLine>
        <SettingsField
          label="Similarity"
          changed={voice.similarity_percent !== saved.similarity_percent}
        >
          <Slider
            aria-label="Similarity"
            format={(percent) => `${percent}%`}
            value={voice.similarity_percent}
            onValueChange={(similarity_percent) =>
              change({ similarity_percent })
            }
          />
          <span className="type-label flex justify-between text-text-3">
            <span>Freer</span>
            <span>Closer to the original voice</span>
          </span>
        </SettingsField>
        <span className="type-caption text-text-2">
          To hear a change before you save, play a voice in the list above.
        </span>
      </SettingsLine>
    </>
  );
}
