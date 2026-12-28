import type { Bridge, WakeWordTested } from "@heem/bridge";
import { askInBackground } from "@heem/screens/waits";
import {
  Button,
  FieldMessage,
  PageHead,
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
import { DownloadFailure } from "../../models/ModelRows";
import { ReferralLink } from "../../ReferralLink";
import { ELEVENLABS_LINK } from "../../referralLinks";
import {
  FoldedSettings,
  InterruptionNumbers,
  TurnEndChoice,
} from "../../turnTaking/TurnTakingFields";
import {
  COUNTS_WHEN_IDLE,
  interruptionFits,
} from "../../turnTaking/turnTaking";
import { keptTyped } from "../../typed/keptTyped";
import { useKeptWhileOpen } from "../../typed/useTyped";
import {
  LANGUAGES,
  PARAKEET,
  SPEECH_TO_TEXT,
  type SpeechApi,
  type SpeechChoice,
  type SpeechSettingName,
} from "./api";
import { CloudTranscription } from "./CloudTranscription";
import { CloudVoicesGroup } from "./CloudVoicesGroup";
import { companyTitle, useVoiceList } from "./cloudVoices";
import { useFavourites } from "./favourites";
import { MicrophoneTest } from "./MicrophoneTest";
import { MissingListeningModels } from "./MissingListeningModels";
import type { Microphone } from "./microphone";
import { ParakeetNote } from "./ParakeetNote";
import {
  changedDevices,
  draftWithKept,
  SPEECH_FORM,
  type SpeechDraft,
  speechChangeCount,
  type UnsavedSpeech,
  unsavedSpeech,
  untouchedDraft,
  withDeviceSensitivity,
  withVoice,
} from "./speechDraft";
import { selectorVoices, useSpeechModels } from "./speechModels";
import { VoiceSelector } from "./VoiceSelector";

/** What the three Test buttons found; for the preview it may start filled. */
export type SpeechResults = {
  heardText?: string;
  voicePlayed?: boolean;
  wake?: WakeWordTested;
};

const heardLine = (text: string) =>
  text ? `Heard: “${text}”` : "Nothing was heard.";

function wakeLine({ transcript, closest }: WakeWordTested): string {
  if (!transcript.trim()) return "Nothing was heard.";
  if (!closest) return `${heardLine(transcript)} No assistant has a wake word.`;
  const alike = `“${closest.phrase}”, ${Math.floor(closest.score * 100)}% alike`;
  return closest.wakes
    ? `Woke: ${alike}.`
    : `Did not wake: ${alike}. ${heardLine(transcript)}`;
}

const TEST_SENTENCE = "Hello, I am your assistant.";

/** Each setting by its name on the page, for a line that says it was not saved. */
const TITLES: Record<SpeechSettingName, string> = {
  speechToText: "Speech to text",
  textToSpeech: "The provider of the voice",
  language: "Language",
  voice: "Household voice",
  wakeSensitivity: "Household sensitivity",
  turnEndMs: "How long Heem waits when you pause",
  interruption: "When you talk over an answer",
  keepWrongMatchClips: "Keep the sound of a wrong voice match",
};

const NOT_SAVED = "The server did not save this.";

const toOptions = (choices: readonly SpeechChoice[]) =>
  choices.map((choice) => ({ value: choice.value, label: choice.title }));

const percent = (value: number) => `${Math.round(value * 100)}%`;

/**
 * A sensitivity in whole hundredths, rounded down: so one minus it is the
 * needed score as the summoning log rounds it, up
 * (apps/server/src/summoning/store.rs).
 */
const inHundredths = (sensitivity: number) =>
  Math.floor(sensitivity * 100 + 1e-4) / 100;

/** A Test button with its result line next to it. */
function TestLine(props: { onTest: () => Promise<void>; result?: string }) {
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState("");
  const run = async () => {
    setBusy(true);
    setProblem("");
    try {
      await props.onTest();
    } catch (error) {
      setProblem(error instanceof Error ? error.message : String(error));
    } finally {
      setBusy(false);
    }
  };
  return (
    <div className="flex min-w-[0] items-center gap-3">
      <Button size="small" waiting={busy} onClick={run}>
        Test
      </Button>
      <span className="type-body min-w-[0] text-text-2">
        {problem || props.result}
      </span>
    </div>
  );
}

/** The speech page: listening, talking and the wake word, saved with the Save bar. */
export function SpeechPage(props: {
  speechApi: SpeechApi;
  /** For an admin: offers the download of missing speech models. */
  bridge?: Bridge;
  /** For the preview only: a draft that differs from the saved settings. */
  initialDraft?: SpeechDraft;
  /** For the preview only: test results already shown. */
  initialResults?: SpeechResults;
  /** For the preview only: the speech to text test listens. */
  listening?: boolean;
  /** For the preview and the tests: stands in for the browser's microphone. */
  microphone?: Microphone;
  /** Tells the host whether the page holds unsaved changes. */
  onChangedChange?: (changed: boolean) => void;
  /** The host asks for a save by raising this number. */
  saveRequest?: number;
  /** A save failed, or could not start: the changes are still on the page. */
  onSaveFailed?: () => void;
}) {
  const { speechApi, onChangedChange } = props;
  const [saved, setSaved] = useState<SpeechDraft | undefined>();
  const [draft, setDraft] = useState<SpeechDraft | undefined>();
  const { heardText, wake } = props.initialResults ?? {};
  const [voicePlayed, setVoicePlayed] = useState(
    props.initialResults?.voicePlayed ?? false,
  );
  const [saving, setSaving] = useState(false);
  const [problem, setProblem] = useState("");
  // The settings the server did not take at the last save.
  const [refused, setRefused] = useState<readonly SpeechSettingName[]>([]);
  // The advanced part is folded at first; a number that does not fit opens it.
  const [advancedOpen, setAdvancedOpen] = useState(false);
  const [showNumberProblems, setShowNumberProblems] = useState(false);
  // What was edited before the browser loaded the page again.
  const [kept] = useState(() => keptTyped<UnsavedSpeech>(SPEECH_FORM));
  // The cloud voice keys typed and not saved, by provider name.
  const [keyDrafts, setKeyDrafts] = useState<Record<string, string>>({});
  const voiceList = useVoiceList(speechApi);
  const { voices, companies, writers } = voiceList;
  const { favourites, setFavourite, favouriteProblem } =
    useFavourites(speechApi);
  const speechModels = useSpeechModels(props.bridge, voiceList);

  useEffect(() => {
    let current = true;
    Promise.all([speechApi.settings(), speechApi.devices()]).then(
      ([settings, devices]) => {
        if (!current) return;
        setSaved({ settings, devices });
        setDraft(
          props.initialDraft ?? draftWithKept({ settings, devices }, kept),
        );
      },
    );
    return () => {
      current = false;
    };
  }, [speechApi, props.initialDraft, kept]);

  // Until the page is loaded, what was kept stays kept.
  useKeptWhileOpen(
    SPEECH_FORM,
    saved && draft ? unsavedSpeech(saved, draft) : kept,
  );

  // A company with voices that also writes down speech has one key for both.
  const typedKeys = [
    ...companies,
    ...writers.filter(
      (one) =>
        !companies.some((other) => other.providerName === one.providerName),
    ),
  ].filter((one) => keyDrafts[one.providerName]?.trim());
  const changeCount =
    saved && draft ? speechChangeCount(saved, draft) + typedKeys.length : 0;
  const changed = changeCount > 0;
  useEffect(() => {
    onChangedChange?.(changed);
  }, [changed, onChangedChange]);
  useEffect(
    () => () => {
      onChangedChange?.(false);
    },
    [onChangedChange],
  );
  // The host asks for a save by raising `saveRequest`.
  const saveNow = useRef<() => Promise<void>>(async () => {});
  const lastRequest = useRef(props.saveRequest);
  useEffect(() => {
    if (props.saveRequest === lastRequest.current) return;
    lastRequest.current = props.saveRequest;
    saveNow.current().catch(() => {});
  }, [props.saveRequest]);

  if (!saved || !draft) return null;
  const { settings, devices } = draft;

  const writer = writers.find(
    (one) => one.providerName === settings.speechToText,
  );

  const setSettings = (next: SpeechDraft["settings"]) =>
    setDraft({ ...draft, settings: next });
  const interruptionChanged =
    JSON.stringify(settings.interruption) !==
    JSON.stringify(saved.settings.interruption);
  const clipsChanged =
    settings.keepWrongMatchClips !== saved.settings.keepWrongMatchClips;
  const notSaved = (name: SpeechSettingName) =>
    refused.includes(name) ? NOT_SAVED : undefined;

  const save = async () => {
    setProblem("");
    setRefused([]);
    if (interruptionChanged && !interruptionFits(settings.interruption)) {
      setAdvancedOpen(true);
      setShowNumberProblems(true);
      setProblem("One of the advanced numbers does not fit.");
      props.onSaveFailed?.();
      return;
    }
    setSaving(true);
    try {
      for (const company of typedKeys) {
        const { providerName } = company;
        await speechApi.saveCompanyKey(company, keyDrafts[providerName] ?? "");
        setKeyDrafts((now) => ({ ...now, [providerName]: "" }));
      }
      if (typedKeys.length > 0) await voiceList.reload();
      const result = await speechApi.saveSettings(saved.settings, settings);
      // What was refused stays a change on the page.
      const now = {
        ...settings,
        ...result.now,
        ...Object.fromEntries(
          result.refused.map((name) => [name, saved.settings[name]]),
        ),
      };
      setSaved({ settings: now, devices: saved.devices });
      if (now.speechToText !== saved.settings.speechToText) {
        speechModels.reload();
        askInBackground(voiceList.reload);
      }
      // What another admin saved meanwhile shows too, unless it was edited since.
      setDraft((shown) => {
        if (!shown) return shown;
        const news = Object.entries(result.now).filter(
          ([name]) =>
            shown.settings[name as SpeechSettingName] ===
            settings[name as SpeechSettingName],
        );
        return {
          ...shown,
          settings: { ...shown.settings, ...Object.fromEntries(news) },
        };
      });
      setRefused(result.refused);
      for (const device of changedDevices(saved.devices, devices)) {
        await speechApi.saveDevice(device);
      }
      setSaved({ settings: now, devices });
      if (result.refused.length > 0) {
        if (
          result.refused.includes("interruption") ||
          result.refused.includes("keepWrongMatchClips")
        )
          setAdvancedOpen(true);
        const titles = result.refused.map((name) => TITLES[name]);
        throw new Error(`The server did not save: ${titles.join(", ")}.`);
      }
      setShowNumberProblems(false);
    } catch (error) {
      setProblem(error instanceof Error ? error.message : String(error));
      props.onSaveFailed?.();
    } finally {
      setSaving(false);
    }
  };

  saveNow.current = save;

  return (
    <div className="flex min-w-[0] flex-col gap-4 px-pad">
      <PageHead
        title="Speech"
        sentence="How the assistant listens and talks. Each assistant can use its own voice and language."
      />

      <SettingsGroup heading="Listening">
        <SettingsLine>
          <Select
            label="Speech to text"
            options={toOptions(SPEECH_TO_TEXT)}
            value={settings.speechToText}
            changed={settings.speechToText !== saved.settings.speechToText}
            onValueChange={(speechToText) =>
              setSettings({ ...settings, speechToText })
            }
          />
          {writer ? (
            <CloudTranscription
              company={writer}
              hasVoices={companies.some(
                (one) => one.providerName === writer.providerName,
              )}
              keyDraft={keyDrafts[writer.providerName] ?? ""}
              onKeyDraft={(key) =>
                setKeyDrafts((now) => ({ ...now, [writer.providerName]: key }))
              }
            />
          ) : null}
          {settings.speechToText === PARAKEET ? (
            <ParakeetNote state={voiceList.parakeet} />
          ) : null}
          <MicrophoneTest
            speechApi={speechApi}
            prompt={
              writer
                ? `Listening for 8 seconds at most, for ${companyTitle(writer.providerName)}. Say something.`
                : "Listening for 8 seconds at most. Say something."
            }
            microphone={props.microphone}
            off={
              settings.speechToText === saved.settings.speechToText
                ? undefined
                : "Save to test this provider."
            }
            onHeard={async (frames) =>
              heardLine(await speechApi.testSpeechToText(frames))
            }
            initialResult={
              heardText === undefined ? undefined : heardLine(heardText)
            }
            initialStep={props.listening ? "listening" : undefined}
          />
          <MissingListeningModels
            models={speechModels.models}
            running={speechModels.downloading}
            requesting={speechModels.requesting}
            onDownload={speechModels.download}
          />
        </SettingsLine>
      </SettingsGroup>

      <SettingsGroup
        heading="When you pause"
        sentence={`For every device without its own choice, on its page under Devices. ${COUNTS_WHEN_IDLE}`}
      >
        <TurnEndChoice
          value={settings.turnEndMs}
          changed={settings.turnEndMs !== saved.settings.turnEndMs}
          message={notSaved("turnEndMs")}
          onValueChange={(turnEndMs) => setSettings({ ...settings, turnEndMs })}
        />
      </SettingsGroup>

      <SettingsGroup heading="Talking">
        <SettingsLine>
          <VoiceSelector
            label="Household voice"
            speechApi={speechApi}
            voices={selectorVoices(speechModels.models, voices)}
            companies={companies}
            listProblem={voices.length === 0 ? voiceList.problem : undefined}
            onRetryList={voiceList.reload}
            onDownload={speechModels.download}
            voiceId={settings.voice}
            language={settings.language}
            favourites={favourites}
            onFavouriteChange={setFavourite}
            onChoose={(voice) => setSettings(withVoice(settings, voice))}
          />
          {settings.textToSpeech === "elevenlabs" ? (
            <ReferralLink
              href={ELEVENLABS_LINK.address}
              isReferralAddress={ELEVENLABS_LINK.isReferralAddress}
            >
              Get an ElevenLabs key
            </ReferralLink>
          ) : null}
          <DownloadFailure
            models={speechModels.models.filter(
              (one) => one.model_kind === "voice",
            )}
            action={
              <Button
                size="small"
                waiting={speechModels.requesting}
                disabled={speechModels.downloading}
                onClick={speechModels.download}
              >
                Retry
              </Button>
            }
          />
        </SettingsLine>
        <SettingsLine>
          <Select
            label="Language"
            options={toOptions(LANGUAGES)}
            value={settings.language}
            changed={settings.language !== saved.settings.language}
            onValueChange={(language) => setSettings({ ...settings, language })}
          />
          <TestLine
            onTest={async () => {
              await speechApi.testVoice(
                {
                  textToSpeech: settings.textToSpeech,
                  voice: settings.voice,
                  language: settings.language,
                },
                TEST_SENTENCE,
              );
              setVoicePlayed(true);
            }}
            result={voicePlayed ? "Played." : undefined}
          />
        </SettingsLine>
      </SettingsGroup>

      <CloudVoicesGroup
        companies={companies}
        voices={voices}
        keyDrafts={keyDrafts}
        onKeyDraft={(providerName, key) =>
          setKeyDrafts((now) => ({ ...now, [providerName]: key }))
        }
      />

      <SettingsGroup heading="Wake word">
        <SettingsLine>
          <SettingsField
            label="Household sensitivity"
            changed={
              settings.wakeSensitivity !== saved.settings.wakeSensitivity
            }
          >
            <Slider
              aria-label="Household sensitivity"
              min={0}
              max={1}
              step={0.01}
              format={percent}
              value={inHundredths(settings.wakeSensitivity)}
              onValueChange={(wakeSensitivity) =>
                setSettings({ ...settings, wakeSensitivity })
              }
            />
            <span className="type-label flex justify-between text-text-3">
              <span>Wakes less easily</span>
              <span>Wakes more easily</span>
            </span>
          </SettingsField>
          <span className="type-label text-text-2">
            Wakes when it sounds{" "}
            {percent(1 - inHundredths(settings.wakeSensitivity))} alike or more.
            Logs, Summoning shows how close each try was.
          </span>
          <MicrophoneTest
            speechApi={speechApi}
            prompt="Listening for 8 seconds at most. Say a wake word."
            microphone={props.microphone}
            onHeard={async (frames) =>
              wakeLine(
                await speechApi.testWakeWord(frames, settings.wakeSensitivity),
              )
            }
            initialResult={wake ? wakeLine(wake) : undefined}
          />
        </SettingsLine>
        {devices.map((device) => {
          const own = device.wakeSensitivity !== null;
          return (
            <Setting
              key={device.deviceId}
              title={device.deviceName}
              description={
                own
                  ? percent(inHundredths(device.wakeSensitivity ?? 0))
                  : "Household default"
              }
              changed={changedDevices(saved.devices, [device]).length > 0}
            >
              {own ? (
                <Slider
                  className="w-[12rem] shrink-0"
                  aria-label={`${device.deviceName} sensitivity`}
                  min={0}
                  max={1}
                  step={0.01}
                  format={percent}
                  value={inHundredths(device.wakeSensitivity ?? 0)}
                  onValueChange={(value) =>
                    setDraft({
                      ...draft,
                      devices: withDeviceSensitivity(
                        devices,
                        device.deviceId,
                        value,
                      ),
                    })
                  }
                />
              ) : null}
              <Toggle
                aria-label={`Own sensitivity for ${device.deviceName}`}
                checked={own}
                onCheckedChange={(on) =>
                  setDraft({
                    ...draft,
                    devices: withDeviceSensitivity(
                      devices,
                      device.deviceId,
                      on ? settings.wakeSensitivity : null,
                    ),
                  })
                }
              />
            </Setting>
          );
        })}
      </SettingsGroup>

      <SettingsGroup heading="Advanced">
        <FoldedSettings
          title="Advanced settings"
          description="Talking over an answer, and sound clips."
          changed={interruptionChanged || clipsChanged}
          open={advancedOpen}
          onOpenChange={setAdvancedOpen}
        >
          <InterruptionNumbers
            texts={settings.interruption}
            saved={saved.settings.interruption}
            showProblems={showNumberProblems}
            message={notSaved("interruption")}
            onChange={(interruption) =>
              setSettings({ ...settings, interruption })
            }
          />
          <div className="border-0 border-t border-solid border-line">
            <Setting
              title={TITLES.keepWrongMatchClips}
              description="When somebody reports that Heem took them for another person, admins can listen to what was said. A clip is kept for 30 days at most."
              changed={clipsChanged}
            >
              <Toggle
                aria-label={TITLES.keepWrongMatchClips}
                checked={settings.keepWrongMatchClips}
                onCheckedChange={(keepWrongMatchClips) =>
                  setSettings({ ...settings, keepWrongMatchClips })
                }
              />
            </Setting>
            {refused.includes("keepWrongMatchClips") ? (
              <SettingsLine>
                <FieldMessage>{NOT_SAVED}</FieldMessage>
              </SettingsLine>
            ) : null}
          </div>
        </FoldedSettings>
      </SettingsGroup>

      {favouriteProblem || speechModels.problem ? (
        <p className="type-body m-[0] text-danger">
          {favouriteProblem || speechModels.problem}
        </p>
      ) : null}

      <PageSaveBar
        problem={problem}
        changeCount={changeCount}
        saving={saving}
        onDiscard={() => {
          setKeyDrafts({});
          setDraft(untouchedDraft(saved));
          setProblem("");
          setRefused([]);
          setShowNumberProblems(false);
        }}
        onSave={save}
      />
    </div>
  );
}
