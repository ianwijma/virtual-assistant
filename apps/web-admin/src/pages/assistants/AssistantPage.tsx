import { Trash, X } from "@heem/assets/icons";
import {
  Banner,
  Button,
  CharacterCard,
  Chip,
  DangerSection,
  Field,
  Icon,
  PageHead,
  Segmented,
  Select,
  Setting,
  SettingsField,
  SettingsGroup,
  SettingsLine,
  Slider,
  Toggle,
} from "@heem/ui";
import { useEffect, useRef, useState } from "react";
import { PageSaveBar } from "../../frame/PageSaveBar";
import { keptTyped, unsavedFields } from "../../typed/keptTyped";
import { useKeptWhileOpen } from "../../typed/useTyped";
import {
  type AiProvider,
  type AiProvidersApi,
  usableProviders,
} from "../ai/api";
import { ModelSelector } from "../ai/ModelSelector";
import { nameAndEmail } from "../member/memberCalls";
import {
  LANGUAGES,
  type SpeechApi,
  type SpeechChoice,
  type SpeechVoice,
} from "../speech/api";
import {
  type CloudCompany,
  companyOfVoice,
  useVoiceList,
} from "../speech/cloudVoices";
import { useFavourites } from "../speech/favourites";
import { SentToLine, VoiceSelector } from "../speech/VoiceSelector";
import { AssistantFigure } from "./AssistantFigure";
import type {
  Assistant,
  AssistantDevice,
  AssistantModule,
  AssistantPerson,
  AssistantsApi,
  NewAssistant,
} from "./api";
import { sameOwner } from "./api";
import {
  draftProblem,
  isDraftChanged,
  newAssistantDraft,
  STRICTNESS,
  withModule,
  withoutWakePhrase,
  withWakePhrase,
} from "./assistantDraft";
import { chosenLook, figureLook, figureOptions } from "./figures";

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
  /** Called whenever the page has unsaved changes (true) or none (false). */
  onChangedChange?: (changed: boolean) => void;
  /** Raise this number to ask the page to save, as if Save was pressed. */
  saveRequest?: number;
  /**
   * A member's own assistant: it belongs to the member, and the AI provider,
   * model and voice are left out (the server refuses those lists to a member
   * and fills the provider and model itself).
   */
  member?: boolean;
};

// The "Belongs to" select needs a value for the household.
const HOUSEHOLD_OWNER = "";

const toOptions = (choices: readonly SpeechChoice[]) =>
  choices.map((choice) => ({ value: choice.value, label: choice.title }));

/** Before an assistant's id: the name of its unsaved changes, kept for the tab. */
export const ASSISTANT_FORMS = "panel/assistants/";

/** Stands for the assistant that is being added where an id would be. */
export const NEW_ASSISTANT = "new";

/** The page of one assistant, or of a new one. Changes wait for Save. */
export function AssistantPage({
  assistantsApi,
  aiProvidersApi,
  speechApi,
  assistant,
  onSaved,
  onRemoved,
  onDiscarded,
  onChangedChange,
  saveRequest = 0,
  member = false,
}: AssistantPageProps) {
  const [providers, setProviders] = useState<AiProvider[]>([]);
  const [modules, setModules] = useState<AssistantModule[]>([]);
  const [people, setPeople] = useState<AssistantPerson[]>([]);
  const [devices, setDevices] = useState<AssistantDevice[]>([]);
  const voiceList = useVoiceList(speechApi, member);
  const [loaded, setLoaded] = useState(false);
  const [loadProblem, setLoadProblem] = useState("");
  // Raised by Try again to load the lists once more.
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    let current = true;
    setLoadProblem("");
    // The voice list is not here: a failed one only touches the voice selector.
    Promise.all([
      member ? Promise.resolve([]) : aiProvidersApi.list(),
      assistantsApi.modules(),
      assistantsApi.people(),
      assistantsApi.devices(),
    ])
      .then(([listedProviders, listedModules, listedPeople, listedDevices]) => {
        if (!current) return;
        setProviders(listedProviders);
        setModules(listedModules);
        setPeople(listedPeople);
        setDevices(listedDevices);
        setLoaded(true);
      })
      .catch((error) => {
        if (current)
          setLoadProblem(
            error instanceof Error ? error.message : String(error),
          );
      });
    return () => {
      current = false;
    };
  }, [aiProvidersApi, assistantsApi, attempt, member]);

  if (loadProblem)
    return (
      <div className="flex min-w-0 flex-col gap-2">
        <Banner kind="error">{loadProblem}</Banner>
        <Button className="self-start" onClick={() => setAttempt((n) => n + 1)}>
          Try again
        </Button>
      </div>
    );
  // A new draft takes its provider from the usable ones, so it waits for them.
  if (!loaded) return null;
  return (
    <AssistantForm
      key={assistant?.assistantId ?? "new"}
      assistantsApi={assistantsApi}
      aiProvidersApi={aiProvidersApi}
      speechApi={speechApi}
      assistant={assistant}
      providers={providers}
      modules={modules}
      people={people}
      devices={devices}
      voices={voiceList.voices}
      companies={voiceList.companies}
      voicesProblem={voiceList.voices.length === 0 ? voiceList.problem : ""}
      onRetryVoices={voiceList.reload}
      onSaved={onSaved}
      onRemoved={onRemoved}
      onDiscarded={onDiscarded}
      onChangedChange={onChangedChange}
      saveRequest={saveRequest}
      member={member}
    />
  );
}

function AssistantForm(props: {
  assistantsApi: AssistantsApi;
  aiProvidersApi: AiProvidersApi;
  speechApi: SpeechApi;
  assistant: Assistant | null;
  providers: AiProvider[];
  modules: AssistantModule[];
  people: AssistantPerson[];
  devices: AssistantDevice[];
  voices: SpeechVoice[];
  companies: CloudCompany[];
  voicesProblem: string;
  onRetryVoices: () => void;
  onSaved: (assistant: Assistant) => void;
  onRemoved: (assistantId: string) => void;
  onDiscarded?: () => void;
  onChangedChange?: (changed: boolean) => void;
  saveRequest: number;
  member: boolean;
}) {
  const {
    assistantsApi,
    aiProvidersApi,
    speechApi,
    assistant,
    providers,
    modules,
    people,
    devices,
    voices,
    member,
  } = props;
  const [saved, setSaved] = useState<NewAssistant>(() => {
    if (assistant) return assistant;
    const blank = newAssistantDraft(providers);
    // A member's new assistant is their own: the list holds only the member.
    const self = people[0];
    return member && self
      ? {
          ...blank,
          owner: { kind: "person", personId: self.personId },
          // The server refuses "All devices" to a member; they pick their own.
          devices: { kind: "chosen", deviceIds: [] },
        }
      : blank;
  });
  // What the browser threw away with the page is put back.
  const formName = ASSISTANT_FORMS + (assistant?.assistantId ?? NEW_ASSISTANT);
  const [kept] = useState(() =>
    keptTyped<{ fields?: Partial<NewAssistant>; phrase: string }>(formName),
  );
  const [draft, setDraft] = useState<NewAssistant>({
    ...saved,
    ...kept?.fields,
  });
  const [phrase, setPhrase] = useState(kept?.phrase ?? "");
  const fields = unsavedFields(saved, draft);
  useKeptWhileOpen(
    formName,
    fields || phrase !== "" ? { fields, phrase } : undefined,
  );
  const [saving, setSaving] = useState(false);
  const [problem, setProblem] = useState("");
  const [removeProblem, setRemoveProblem] = useState("");

  // The company that gets the words: that of its own voice, or the household's.
  const [householdCompany, setHouseholdCompany] = useState<string>();
  useEffect(() => {
    let current = true;
    assistantsApi.householdVoiceCompany().then(
      (company) => {
        if (current) setHouseholdCompany(company);
      },
      () => {},
    );
    return () => {
      current = false;
    };
  }, [assistantsApi]);
  const voiceCompany = draft.voice
    ? companyOfVoice(draft.voice)
    : householdCompany;

  const { favourites, setFavourite, favouriteProblem } =
    useFavourites(speechApi);
  const usable = usableProviders(providers);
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
  const ownerOptions = [
    ...(member ? [] : [{ value: HOUSEHOLD_OWNER, label: "Household" }]),
    ...people.map((one) => ({
      value: one.personId,
      label: nameAndEmail({ name: one.personName, email: one.email }),
    })),
  ];
  // A stored owner who is no longer listed stays visible, as it is.
  const owner = draft.owner;
  if (
    owner.kind === "person" &&
    !people.some((one) => one.personId === owner.personId)
  ) {
    ownerOptions.push({ value: owner.personId, label: owner.personId });
  }
  const chosenDeviceIds =
    draft.devices.kind === "chosen" ? draft.devices.deviceIds : [];
  const changed = isDraftChanged(saved, draft);
  const { onChangedChange } = props;
  useEffect(() => {
    onChangedChange?.(changed);
  }, [changed, onChangedChange]);
  // Leaving the page while it shows changes is the parent's to ask about.
  useEffect(
    () => () => {
      onChangedChange?.(false);
    },
    [onChangedChange],
  );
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
    // A member picks no provider or model: the server fills them.
    const stopped = draftProblem(draft, member ? undefined : saved);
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

  // The parent asks for a save by raising `saveRequest`.
  const saveNow = useRef(save);
  saveNow.current = save;
  const lastRequest = useRef(props.saveRequest);
  useEffect(() => {
    if (props.saveRequest === lastRequest.current) return;
    lastRequest.current = props.saveRequest;
    saveNow.current().catch(() => {});
  }, [props.saveRequest]);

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

  const look = figureLook(draft.figure);
  const shownName = draft.assistantName.trim() || "New assistant";
  return (
    <div className="flex min-w-0 flex-col gap-4">
      <PageHead
        path={["Assistants", shownName]}
        title={shownName}
        sentence="Who it is, what it thinks with, and what it may do."
      />
      <div className="flex min-w-0 flex-col gap-4 min-[900px]:flex-row-reverse min-[900px]:items-start">
        <CharacterCard
          // In view while the settings scroll, only where it stands beside
          // them. Above them it would lie over them.
          className="min-[900px]:sticky min-[900px]:top-4"
          figure={
            <AssistantFigure
              figure={draft.figure}
              choices={draft.figureChoices}
            />
          }
          name={shownName}
          wakePhrase={draft.wakePhrases[0] ?? ""}
          kind={draft.owner.kind === "household" ? "household" : "personal"}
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
              <Select
                label="Figure"
                options={figureOptions(draft.figure)}
                value={draft.figure}
                changed={draft.figure !== saved.figure}
                onValueChange={(figure) =>
                  // Another figure has other looks; the saved one gets its own back.
                  change({
                    figure,
                    figureChoices:
                      figure === saved.figure ? saved.figureChoices : {},
                  })
                }
              />
            </SettingsLine>
            {look ? (
              <SettingsLine>
                <Select
                  label={look.label}
                  options={look.choices}
                  value={chosenLook(look, draft.figureChoices)}
                  changed={
                    draft.figure === saved.figure &&
                    chosenLook(look, draft.figureChoices) !==
                      chosenLook(look, saved.figureChoices)
                  }
                  onValueChange={(choice) =>
                    change({
                      figureChoices: {
                        ...draft.figureChoices,
                        [look.option]: choice,
                      },
                    })
                  }
                />
              </SettingsLine>
            ) : null}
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
            {member ? null : (
              <SettingsLine>
                <VoiceSelector
                  speechApi={speechApi}
                  voices={voices}
                  companies={props.companies}
                  listProblem={props.voicesProblem}
                  onRetryList={props.onRetryVoices}
                  voiceId={draft.voice}
                  language={draft.language}
                  favourites={favourites}
                  onFavouriteChange={setFavourite}
                  onChoose={(voice) => change({ voice: voice.voiceId })}
                />
                {/* The selector has no place for "no voice of its own", so this stands beside it. */}
                {draft.voice === null ? (
                  <>
                    <span className="type-caption text-text-3">
                      Using the household voice.
                    </span>
                    {voiceCompany ? (
                      <SentToLine company={voiceCompany} />
                    ) : null}
                  </>
                ) : (
                  <Button
                    size="small"
                    className="self-start"
                    onClick={() => change({ voice: null })}
                  >
                    Use the household voice
                  </Button>
                )}
              </SettingsLine>
            )}
            {/* A member chooses no voice, but may know where the words go. */}
            {member && voiceCompany ? (
              <SettingsLine>
                <SettingsField label="Voice">
                  <SentToLine company={voiceCompany} />
                </SettingsField>
              </SettingsLine>
            ) : null}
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
                hint="Who it is and what it cares about."
                value={draft.personality}
                changed={draft.personality !== saved.personality}
                onValueChange={(personality) => change({ personality })}
              />
            </SettingsLine>
            <SettingsLine>
              <Field
                multiline
                label="Way of talking"
                placeholder="The same as the household"
                hint="How long its answers are, and what it does when it is unsure. Empty: the household's words."
                value={draft.wayOfTalking}
                changed={draft.wayOfTalking !== saved.wayOfTalking}
                onValueChange={(wayOfTalking) => change({ wayOfTalking })}
              />
            </SettingsLine>
          </SettingsGroup>

          {member ? null : (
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
                      // A model belongs to its provider: a new provider starts with none chosen.
                      if (provider)
                        change({
                          providerName: provider.providerName,
                          modelName: "",
                        });
                    }}
                  />
                </SettingsLine>
              )}
              <SettingsLine>
                <ModelSelector
                  key={draft.providerName ?? ""}
                  aiProvidersApi={aiProvidersApi}
                  provider={providers.find(
                    (one) => one.providerName === draft.providerName,
                  )}
                  modelName={draft.modelName}
                  favourites={favourites}
                  onFavouriteChange={setFavourite}
                  onChoose={(modelName) => change({ modelName })}
                />
              </SettingsLine>
            </SettingsGroup>
          )}

          {member ? null : (
            <SettingsGroup heading="Recognising voices">
              <SettingsLine>
                <SettingsField
                  label="How strict"
                  changed={draft.strictnessPercent !== saved.strictnessPercent}
                >
                  <Slider
                    aria-label="How strict"
                    min={STRICTNESS.lowest}
                    max={STRICTNESS.highest}
                    format={(percent) => `${percent}%`}
                    value={draft.strictnessPercent ?? STRICTNESS.usual}
                    onValueChange={(strictnessPercent) =>
                      change({ strictnessPercent })
                    }
                  />
                  <span className="type-label flex justify-between text-text-3">
                    <span>Knows you more easily</span>
                    <span>Fewer mix-ups</span>
                  </span>
                </SettingsField>
                <span className="type-caption text-text-2">
                  Too low: it may take someone else for you. Too high: it may
                  not know you. {STRICTNESS.usual}% is the default.
                </span>
              </SettingsLine>
            </SettingsGroup>
          )}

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

          <SettingsGroup heading="Assigned to">
            <SettingsLine>
              <Select
                label="Belongs to"
                options={ownerOptions}
                value={
                  draft.owner.kind === "person"
                    ? draft.owner.personId
                    : HOUSEHOLD_OWNER
                }
                changed={!sameOwner(draft.owner, saved.owner)}
                onValueChange={(value) =>
                  change({
                    owner:
                      value === HOUSEHOLD_OWNER
                        ? { kind: "household" }
                        : { kind: "person", personId: value },
                  })
                }
              />
            </SettingsLine>
            {member && draft.devices.kind === "all" ? (
              // On all devices: a member cannot narrow that, so it is read-only.
              <SettingsLine>
                <Field label="Devices" readOnly value="All" />
              </SettingsLine>
            ) : null}
            {member ? null : (
              <SettingsLine>
                <SettingsField
                  label="Devices"
                  changed={draft.devices.kind !== saved.devices.kind}
                >
                  <Segmented
                    aria-label="Devices"
                    block
                    options={[
                      { value: "all", label: "All" },
                      { value: "chosen", label: "Chosen" },
                    ]}
                    value={draft.devices.kind}
                    onValueChange={(value) =>
                      change({
                        devices:
                          value === "chosen"
                            ? { kind: "chosen", deviceIds: chosenDeviceIds }
                            : { kind: "all" },
                      })
                    }
                  />
                </SettingsField>
              </SettingsLine>
            )}
            {draft.devices.kind === "chosen"
              ? devices.map((one) => (
                  <Setting
                    key={one.deviceId}
                    title={one.deviceName}
                    changed={
                      chosenDeviceIds.includes(one.deviceId) !==
                      (saved.devices.kind === "chosen" &&
                        saved.devices.deviceIds.includes(one.deviceId))
                    }
                  >
                    <Toggle
                      aria-label={one.deviceName}
                      checked={chosenDeviceIds.includes(one.deviceId)}
                      onCheckedChange={(on) =>
                        change({
                          devices: {
                            kind: "chosen",
                            deviceIds: on
                              ? [...chosenDeviceIds, one.deviceId]
                              : chosenDeviceIds.filter(
                                  (id) => id !== one.deviceId,
                                ),
                          },
                        })
                      }
                    />
                  </Setting>
                ))
              : null}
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
      <PageSaveBar
        problem={problem || favouriteProblem}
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
    </div>
  );
}
