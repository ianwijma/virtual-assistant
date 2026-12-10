import {
  Cloud,
  HardDrives,
  Lightning,
  Sparkle,
  Waveform,
} from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import { useState } from "react";
import {
  SettingsGroup,
  SettingsLine,
} from "../../composed/frames/settings-group/SettingsGroup";
import { Backdrop } from "../surface/Surface";
import { Selector, type SelectorProps } from "./Selector";
import {
  type SelectorEntry,
  type SelectorEntryKey,
  type SelectorProvider,
  sameEntry,
} from "./selector";

const meta: Meta<typeof Selector> = {
  title: "Core/Selector",
  component: Selector,
};
export default meta;
type Story = StoryObj<typeof Selector>;

const piperVoices: SelectorEntry[] = [
  { id: "lj", name: "LJ Speech", description: "English (US) · 63 MB" },
  { id: "amy", name: "Amy", description: "English (US) · 63 MB" },
  { id: "ryan", name: "Ryan", description: "English (US) · 116 MB" },
  {
    id: "pim",
    name: "Pim",
    description: "Nederlands (NL) · 63 MB",
    download: { state: "available", size: "63 MB" },
  },
  {
    id: "nathalie",
    name: "Nathalie",
    description: "Nederlands (BE) · 63 MB",
    download: { state: "downloading", percent: 42 },
  },
];

const voiceProviders: SelectorProvider[] = [
  {
    id: "piper",
    name: "Piper",
    description: "Runs on this server",
    mark: <Waveform />,
    entryList: { state: "loaded", entries: piperVoices },
  },
  {
    id: "kokoro",
    name: "Kokoro",
    description: "Runs on this server",
    mark: <Lightning />,
    entryList: {
      state: "loaded",
      entries: [
        { id: "heart", name: "Heart", description: "English (US)" },
        { id: "bella", name: "Bella", description: "English (US)" },
        { id: "emma", name: "Emma", description: "English (UK)" },
        { id: "nicole", name: "Nicole", description: "English (US)" },
      ],
    },
  },
  {
    id: "elevenlabs",
    name: "ElevenLabs",
    description: "Cloud, needs a key",
    mark: <Cloud />,
    entryList: {
      state: "loaded",
      entries: [
        { id: "rachel", name: "Rachel", description: "English (US) · cloud" },
        { id: "daniel", name: "Daniel", description: "English (UK) · cloud" },
      ],
    },
  },
];

const modelProviders: SelectorProvider[] = [
  {
    id: "openrouter",
    name: "OpenRouter",
    description: "Cloud, many makers",
    mark: <Cloud />,
    entryList: {
      state: "loaded",
      entries: [
        {
          id: "openai/gpt-4o-mini",
          name: "openai/gpt-4o-mini",
          description: "OpenAI · cloud",
        },
        {
          id: "anthropic/claude-haiku",
          name: "anthropic/claude-haiku",
          description: "Anthropic · cloud",
        },
        {
          id: "google/gemini-flash",
          name: "google/gemini-flash",
          description: "Google · cloud",
        },
        {
          id: "mistralai/mistral-small",
          name: "mistralai/mistral-small",
          description: "Mistral · cloud",
        },
      ],
    },
  },
  {
    id: "ollama",
    name: "Ollama",
    description: "Runs on this server",
    mark: <HardDrives />,
    entryList: {
      state: "loaded",
      entries: [
        {
          id: "llama3.2",
          name: "llama3.2",
          description: "3B · 2.0 GB · on this server",
        },
        {
          id: "qwen3:8b",
          name: "qwen3:8b",
          description: "8B · 5.2 GB · on this server",
        },
        {
          id: "mistral-nemo",
          name: "mistral-nemo",
          description: "12B · 7.1 GB · on this server",
        },
        {
          id: "gemma3:12b",
          name: "gemma3:12b",
          description: "12B · 8.1 GB · not pulled",
          download: { state: "available", size: "8.1 GB" },
        },
        {
          id: "phi4",
          name: "phi4",
          description: "14B · 9.1 GB · pulling",
          download: { state: "downloading", percent: 64 },
        },
      ],
    },
  },
];

const sentence = "Hello, this is how I sound.";

/** A selector whose choice, stars, preview and sentence work, as a host would keep them. */
function Kept(
  props: Omit<SelectorProps, "onChoose"> & {
    startChosen: SelectorEntryKey;
    startFavourites: SelectorEntryKey[];
    startPreviewing?: SelectorEntryKey;
    voices?: boolean;
  },
) {
  const { startChosen, startFavourites, startPreviewing, voices, ...rest } =
    props;
  const [chosen, setChosen] = useState(startChosen);
  const [favourites, setFavourites] = useState(startFavourites);
  const [previewing, setPreviewing] = useState(startPreviewing);
  const [spoken, setSpoken] = useState(sentence);
  return (
    <Selector
      {...rest}
      chosen={chosen}
      onChoose={setChosen}
      favourites={favourites}
      onFavouriteToggle={(entry, favourite) =>
        setFavourites((all) =>
          favourite
            ? [...all, entry]
            : all.filter((one) => !sameEntry(one, entry)),
        )
      }
      previewing={previewing}
      onPreviewStart={voices ? setPreviewing : undefined}
      onPreviewStop={voices ? () => setPreviewing(undefined) : undefined}
      onClose={voices ? () => setPreviewing(undefined) : undefined}
      previewSentence={voices ? spoken : undefined}
      previewSentenceDefault={voices ? sentence : undefined}
      onPreviewSentenceChange={voices ? setSpoken : undefined}
      onDownloadStart={() => {}}
      onDownloadCancel={() => {}}
    />
  );
}

function VoiceSelector() {
  return (
    <Kept
      voices
      label="Voice"
      title="Choose a voice"
      entryNoun={{ one: "voice", other: "voices" }}
      providers={voiceProviders}
      startChosen={{ providerId: "piper", entryId: "lj" }}
      startFavourites={[
        { providerId: "piper", entryId: "lj" },
        { providerId: "piper", entryId: "amy" },
        { providerId: "kokoro", entryId: "heart" },
      ]}
      startPreviewing={{ providerId: "piper", entryId: "amy" }}
    />
  );
}

function ModelSelector() {
  return (
    <Kept
      label="Model"
      title="Choose a model"
      entryNoun={{ one: "model", other: "models" }}
      providers={modelProviders}
      startChosen={{ providerId: "ollama", entryId: "llama3.2" }}
      startFavourites={[
        { providerId: "ollama", entryId: "llama3.2" },
        { providerId: "openrouter", entryId: "openai/gpt-4o-mini" },
      ]}
      onChooseByName={() => {}}
      chooseByNameTitle="Use a model by name"
      chooseByNameHint="Type an id the provider knows"
    />
  );
}

/** The voice and the model of an assistant, in a settings group, as the admin pages hold them. */
export const VoiceAndModel: Story = {
  render: () => (
    <Backdrop className="min-h-[720px] w-full max-w-[460px] rounded-xl p-6">
      <SettingsGroup heading="Brain and voice">
        <SettingsLine>
          <VoiceSelector />
        </SettingsLine>
        <SettingsLine>
          <ModelSelector />
        </SettingsLine>
      </SettingsGroup>
    </Backdrop>
  ),
};

/** A narrow screen: the popup is a sheet from the bottom. Look at it 390 wide. */
export const OnAPhone: Story = {
  render: () => (
    <Backdrop className="min-h-[780px] w-full p-4 pt-10">
      <div className="type-title mb-3">Juno</div>
      <SettingsGroup heading="Identity">
        <SettingsLine>
          <VoiceSelector />
        </SettingsLine>
      </SettingsGroup>
    </Backdrop>
  ),
};

/** Entries that load per provider: one loading, one failed, one empty, one that cannot be used. */
function LoadingSelector() {
  const [chosen, setChosen] = useState<SelectorEntryKey | undefined>();
  const [providers, setProviders] = useState<SelectorProvider[]>([
    {
      id: "openrouter",
      name: "OpenRouter",
      description: "Cloud, many makers",
      mark: <Cloud />,
      entryCount: 312,
    },
    {
      id: "ollama",
      name: "Ollama",
      description: "Runs on this server",
      mark: <HardDrives />,
      entryList: { state: "failed", message: "Ollama did not answer." },
    },
    {
      id: "local",
      name: "Local files",
      description: "Models in the models folder",
      mark: <HardDrives />,
      entryList: { state: "loaded", entries: [] },
    },
    {
      id: "claude",
      name: "Claude",
      mark: <Sparkle />,
      blocked: {
        reason: "Not signed in",
        actionLabel: "Sign in",
        onAction: () => {},
      },
    },
  ]);
  return (
    <Selector
      label="Model"
      title="Choose a model"
      entryNoun={{ one: "model", other: "models" }}
      providers={providers}
      chosen={chosen}
      onChoose={setChosen}
      onLoadEntries={(providerId) =>
        setProviders((all) =>
          all.map((one) =>
            one.id === providerId
              ? { ...one, entryList: { state: "loading" } }
              : one,
          ),
        )
      }
    />
  );
}

export const LoadingAndBlocked: Story = {
  render: () => (
    <Backdrop className="min-h-[720px] w-full max-w-[460px] rounded-xl p-6">
      <SettingsGroup heading="Brain">
        <SettingsLine>
          <LoadingSelector />
        </SettingsLine>
      </SettingsGroup>
    </Backdrop>
  ),
};
