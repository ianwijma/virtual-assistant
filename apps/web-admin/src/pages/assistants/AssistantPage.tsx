import { Trash, X } from "@heem/assets/icons";
import {
  Banner,
  Button,
  Character,
  CharacterCard,
  Chip,
  DangerSection,
  Field,
  Icon,
  PageHead,
  SaveBar,
  SaveDock,
  Segmented,
  Select,
  Setting,
  SettingsField,
  SettingsGroup,
  SettingsLine,
  saveRoom,
  Toggle,
} from "@heem/ui";
import { useEffect, useState } from "react";
import {
  type AiProvider,
  type AiProvidersApi,
  usableProviders,
} from "../ai/api";
import {
  LANGUAGES,
  type SpeechApi,
  type SpeechChoice,
  VOICES,
} from "../speech/api";
import type {
  Assistant,
  AssistantModule,
  AssistantsApi,
  NewAssistant,
} from "./api";
import {
  draftProblem,
  isDraftChanged,
  newAssistantDraft,
  withModule,
  withoutWakePhrase,
  withWakePhrase,
} from "./assistantDraft";

export type AssistantPageProps = {
  assistantsApi: AssistantsApi;
  aiProvidersApi: AiProvidersApi;
  speechApi: SpeechApi;
  /** The assistant to show; `null` is a new one, drawn as a blank draft. */
  assistant: Assistant | null;
  /** Called with the assistant the server kept, after Save. */
  onSaved: (assistant: Assistant) => void;
  onRemoved: (assistantId: string) => void;
  /** Called when Discard is pressed on a new draft: the draft is left. */
  onDiscarded?: () => void;
};

const HOUSEHOLD_VOICE = "";

const toOptions = (choices: readonly SpeechChoice[]) =>
  choices.map((choice) => ({ value: choice.value, label: choice.title }));

/** The page of one assistant, or of a new one. Changes wait for Save. */
export function AssistantPage({
  assistantsApi,
  aiProvidersApi,
  speechApi,
  assistant,
  onSaved,
  onRemoved,
  onDiscarded,
}: AssistantPageProps) {
  const [providers, setProviders] = useState<AiProvider[]>([]);
  const [modules, setModules] = useState<AssistantModule[]>([]);
  const [textToSpeech, setTextToSpeech] = useState<string | undefined>();
  const [loaded, setLoaded] = useState(false);

  useEffect(() => {
    let current = true;
    Promise.all([
      aiProvidersApi.list(),
      assistantsApi.modules(),
      speechApi.settings(),
    ])
      .then(([listedProviders, listedModules, speechSettings]) => {
        if (!current) return;
        setProviders(listedProviders);
        setModules(listedModules);
        setTextToSpeech(speechSettings.textToSpeech);
        setLoaded(true);
      })
      .catch(() => {});
    return () => {
      current = false;
    };
  }, [aiProvidersApi, assistantsApi, speechApi]);

  // A new draft takes its provider from the usable ones, so it waits for them.
  if (!loaded) return null;
  return (
    <AssistantForm
      key={assistant?.assistantId ?? "new"}
      assistantsApi={assistantsApi}
      assistant={assistant}
      providers={providers}
      modules={modules}
      textToSpeech={textToSpeech}
      onSaved={onSaved}
      onRemoved={onRemoved}
      onDiscarded={onDiscarded}
    />
  );
}

function AssistantForm(props: {
  assistantsApi: AssistantsApi;
  assistant: Assistant | null;
  providers: AiProvider[];
  modules: AssistantModule[];
  textToSpeech: string | undefined;
  onSaved: (assistant: Assistant) => void;
  onRemoved: (assistantId: string) => void;
  onDiscarded?: () => void;
}) {
  const { assistantsApi, assistant, providers, modules, textToSpeech } = props;
  const [saved, setSaved] = useState<NewAssistant>(
    () => assistant ?? newAssistantDraft(providers),
  );
  const [draft, setDraft] = useState<NewAssistant>(saved);
  const [phrase, setPhrase] = useState("");
  const [saving, setSaving] = useState(false);
  const [problem, setProblem] = useState("");
  const [removeProblem, setRemoveProblem] = useState("");

  const usable = usableProviders(providers);
  const voices = textToSpeech ? (VOICES[textToSpeech] ?? []) : [];
  const voiceOptions = [
    { value: HOUSEHOLD_VOICE, label: "Household voice" },
    ...toOptions(voices),
  ];
  // A stored voice the household's provider lacks stays visible, as it is.
  if (draft.voice && !voices.some((one) => one.value === draft.voice)) {
    voiceOptions.push({ value: draft.voice, label: draft.voice });
  }
  const providerOptions = usable.map((provider) => ({
    value: provider.providerName,
    label: provider.title,
  }));
  // A stored provider that is no longer set up stays visible, as it is.
  if (
    draft.providerName &&
    !usable.some((one) => one.providerName === draft.providerName)
  ) {
    const stored = providers.find(
      (one) => one.providerName === draft.providerName,
    );
    providerOptions.push({
      value: draft.providerName,
      label: stored?.title ?? draft.providerName,
    });
  }
  const changed = isDraftChanged(saved, draft);
  // A new assistant is not stored until Save, so the bar shows from the start.
  const changeCount = assistant === null ? 1 : changed ? 1 : 0;
  const change = (patch: Partial<NewAssistant>) => {
    setDraft((now) => ({ ...now, ...patch }));
    setProblem("");
  };

  const addPhrase = () => {
    setDraft((now) => withWakePhrase(now, phrase));
    setPhrase("");
  };

  const save = async () => {
    const stopped = draftProblem(draft);
    if (stopped) {
      setProblem(stopped);
      return;
    }
    setSaving(true);
    try {
      const kept =
        assistant === null
          ? await assistantsApi.add(draft)
          : await assistantsApi.update({
              ...draft,
              assistantId: assistant.assistantId,
            });
      setSaved(kept);
      setDraft(kept);
      props.onSaved(kept);
    } catch (error) {
      setProblem(error instanceof Error ? error.message : String(error));
    } finally {
      setSaving(false);
    }
  };

  const remove = async () => {
    if (assistant === null) return;
    setRemoveProblem("");
    try {
      await assistantsApi.remove(assistant.assistantId);
      props.onRemoved(assistant.assistantId);
    } catch (error) {
      setRemoveProblem(error instanceof Error ? error.message : String(error));
    }
  };

  const shownName = draft.assistantName.trim() || "New assistant";
  return (
    <div className={`relative flex min-w-0 flex-col gap-4 ${saveRoom}`}>
      <PageHead
        path={["Assistants", shownName]}
        title={shownName}
        sentence="Who it is, what it thinks with, and what it may do."
      />
      <div className="flex min-w-0 flex-col gap-4 min-[900px]:flex-row-reverse min-[900px]:items-start">
        <CharacterCard
          sticky
          figure={<Character size={72} />}
          name={shownName}
          wakePhrase={draft.wakePhrases[0] ?? ""}
          kind={draft.scope}
        />
        <div className="flex min-w-0 flex-1 flex-col gap-4">
          <SettingsGroup heading="Identity">
            <SettingsLine>
              <Field
                label="Name"
                value={draft.assistantName}
                changed={draft.assistantName !== saved.assistantName}
                onValueChange={(assistantName) => change({ assistantName })}
              />
            </SettingsLine>
            <SettingsLine>
              <SettingsField label="Wake phrases">
                <div className="flex flex-wrap gap-2">
                  {draft.wakePhrases.map((one) => (
                    <Chip key={one}>
                      {one}
                      <button
                        type="button"
                        aria-label={`Remove ${one}`}
                        className="flex cursor-pointer border-0 bg-transparent p-0 text-inherit"
                        onClick={() =>
                          setDraft((now) => withoutWakePhrase(now, one))
                        }
                      >
                        <Icon icon={X} small />
                      </button>
                    </Chip>
                  ))}
                </div>
                <div className="flex items-end gap-2">
                  <Field
                    className="flex-1"
                    aria-label="New wake phrase"
                    placeholder="Hey Juno"
                    value={phrase}
                    onValueChange={setPhrase}
                    onKeyDown={(event) => {
                      if (event.key === "Enter") addPhrase();
                    }}
                  />
                  <Button onClick={addPhrase}>Add</Button>
                </div>
              </SettingsField>
            </SettingsLine>
            <SettingsLine>
              <Select
                label="Voice"
                options={voiceOptions}
                value={draft.voice ?? HOUSEHOLD_VOICE}
                changed={draft.voice !== saved.voice}
                onValueChange={(value) =>
                  change({ voice: value === HOUSEHOLD_VOICE ? null : value })
                }
              />
            </SettingsLine>
            <SettingsLine>
              <Select
                label="Language"
                options={toOptions(LANGUAGES)}
                value={draft.language}
                changed={draft.language !== saved.language}
                onValueChange={(language) => change({ language })}
              />
            </SettingsLine>
            <SettingsLine>
              <Field
                multiline
                label="Personality"
                hint="How it talks and what it cares about."
                value={draft.personality}
                changed={draft.personality !== saved.personality}
                onValueChange={(personality) => change({ personality })}
              />
            </SettingsLine>
          </SettingsGroup>

          <SettingsGroup heading="Brain">
            {usable.length === 0 ? (
              <SettingsLine>
                <Banner kind="warning">
                  No AI provider is set up. Set one up on AI providers first.
                </Banner>
              </SettingsLine>
            ) : (
              <SettingsLine>
                <Select
                  label="Provider"
                  options={providerOptions}
                  value={draft.providerName ?? undefined}
                  changed={draft.providerName !== saved.providerName}
                  onValueChange={(value) => {
                    const provider = providers.find(
                      (one) => one.providerName === value,
                    );
                    if (provider)
                      change({ providerName: provider.providerName });
                  }}
                />
              </SettingsLine>
            )}
            <SettingsLine>
              <Field
                label="Model"
                hint="The model this assistant uses with its provider."
                value={draft.modelName}
                changed={draft.modelName !== saved.modelName}
                onValueChange={(modelName) => change({ modelName })}
              />
            </SettingsLine>
          </SettingsGroup>

          <SettingsGroup
            heading="Abilities"
            sentence="A module is given whole."
          >
            {modules.map((one) => (
              <Setting
                key={one.moduleName}
                title={one.title}
                description={one.description}
                changed={
                  draft.moduleNames.includes(one.moduleName) !==
                  saved.moduleNames.includes(one.moduleName)
                }
              >
                <Toggle
                  aria-label={one.title}
                  checked={draft.moduleNames.includes(one.moduleName)}
                  onCheckedChange={(given) => {
                    setDraft((now) => withModule(now, one.moduleName, given));
                    setProblem("");
                  }}
                />
              </Setting>
            ))}
          </SettingsGroup>

          <SettingsGroup heading="Scope">
            <SettingsLine>
              <Segmented
                aria-label="Scope"
                options={[
                  { value: "household", label: "Household" },
                  { value: "personal", label: "Personal" },
                ]}
                value={draft.scope}
                onValueChange={(scope) =>
                  change({
                    scope: scope === "personal" ? "personal" : "household",
                  })
                }
              />
            </SettingsLine>
          </SettingsGroup>

          {assistant === null ? null : (
            <>
              {removeProblem ? (
                <Banner kind="error">{removeProblem}</Banner>
              ) : null}
              <DangerSection
                actions={[
                  {
                    id: "remove",
                    icon: <Icon icon={Trash} />,
                    title: "Remove assistant",
                    summary: "Takes this assistant away.",
                    consequence:
                      "The assistant is removed from the household. This cannot be undone.",
                    word: "Remove",
                  },
                ]}
                onConfirm={remove}
              />
            </>
          )}
        </div>
      </div>
      <SaveDock>
        {problem ? (
          <Banner kind="error" className="mb-2">
            {problem}
          </Banner>
        ) : null}
        <SaveBar
          changeCount={changeCount}
          saving={saving}
          onDiscard={() => {
            setDraft(saved);
            setProblem("");
            // A new draft was never stored, so Discard leaves it.
            if (assistant === null) props.onDiscarded?.();
          }}
          onSave={save}
        />
      </SaveDock>
    </div>
  );
}
