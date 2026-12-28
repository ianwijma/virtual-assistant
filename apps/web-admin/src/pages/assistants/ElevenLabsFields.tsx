import type { ElevenLabsVoice } from "@heem/bridge";
import { Button, Select, SettingsField, SettingsLine, Slider } from "@heem/ui";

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

/** What the server uses while nothing is chosen: its default model, and the voice's own values. */
const NOTHING_CHOSEN: ElevenLabsVoice = { model_name: "eleven_v4_turbo" };

/** What ElevenLabs uses for the one value that is not sent. The sliders start here. */
const USUAL = { stability: 50, similarity: 75 };

export type ElevenLabsFieldsProps = {
  /** `null` while nothing is chosen. */
  voice: ElevenLabsVoice | null;
  saved: ElevenLabsVoice | null;
  onChange: (voice: ElevenLabsVoice) => void;
};

/** How an assistant with a voice of ElevenLabs speaks: the model, and how steady and close the voice is. */
export function ElevenLabsFields(props: ElevenLabsFieldsProps) {
  const voice = props.voice ?? NOTHING_CHOSEN;
  const saved = props.saved ?? NOTHING_CHOSEN;
  const change = (patch: Partial<ElevenLabsVoice>) =>
    props.onChange({ ...voice, ...patch });
  // Only what is moved is stored. While neither is, the voice has its own values.
  const isOwn =
    voice.stability_percent === undefined &&
    voice.similarity_percent === undefined;
  const format = (percent: number) => (isOwn ? "Own" : `${percent}%`);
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
            format={format}
            value={voice.stability_percent ?? USUAL.stability}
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
            format={format}
            value={voice.similarity_percent ?? USUAL.similarity}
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
          {isOwn
            ? "The voice uses its own values until you move a slider. "
            : ""}
          To hear a change before you save, play a voice in the list above.
        </span>
        {isOwn ? null : (
          <Button
            size="small"
            className="self-start"
            onClick={() =>
              change({
                stability_percent: undefined,
                similarity_percent: undefined,
              })
            }
          >
            Use the voice's own values
          </Button>
        )}
      </SettingsLine>
    </>
  );
}
