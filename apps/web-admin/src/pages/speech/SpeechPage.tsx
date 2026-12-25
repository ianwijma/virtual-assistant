import type { Bridge } from "@heem/bridge";
import {
  Button,
  PageHead,
  SaveBar,
  SaveDock,
  Select,
  Setting,
  SettingsField,
  SettingsGroup,
  SettingsLine,
  Slider,
  saveRoom,
  Toggle,
} from "@heem/ui";
import { useEffect, useRef, useState } from "react";
import { DownloadFailure } from "../../models/ModelRows";
import { ReferralLink } from "../../ReferralLink";
import { ELEVENLABS_LINK } from "../../referralLinks";
import {
  LANGUAGES,
  SPEECH_TO_TEXT,
  type SpeechApi,
  type SpeechChoice,
  withSpeechDefaults,
} from "./api";
import { CloudVoicesGroup } from "./CloudVoicesGroup";
import { useVoiceList } from "./cloudVoices";
import { useFavourites } from "./favourites";
import { MissingListeningModels } from "./MissingListeningModels";
import {
  changedDevices,
  type SpeechDraft,
  speechChangeCount,
  withDeviceSensitivity,
  withVoice,
} from "./speechDraft";
import { selectorVoices, useSpeechModels } from "./speechModels";
import { VoiceSelector } from "./VoiceSelector";

/** What the three Test buttons found; for the preview it may start filled. */
export type SpeechResults = {
  heardText?: string;
  voicePlayed?: boolean;
  wakeWoke?: boolean;
};

const TEST_SENTENCE = "Hello, I am your assistant.";

const toOptions = (choices: readonly SpeechChoice[]) =>
  choices.map((choice) => ({ value: choice.value, label: choice.title }));

const percent = (value: number) => `${Math.round(value * 100)}%`;

/** A Test button with its result line next to it. */
function TestLine(props: {
  onTest: () => Promise<void>;
  result?: string;
  /** A reason the test is off; shown in place of the result. */
  off?: string;
}) {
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
      <Button
        size="small"
        waiting={busy}
        disabled={props.off !== undefined}
        onClick={run}
      >
        Test
      </Button>
      <span className="type-body min-w-[0] text-text-2">
        {props.off ?? (problem || props.result)}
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
  /** Tells the host whether the page holds unsaved changes. */
  onChangedChange?: (changed: boolean) => void;
  /** The host asks for a save by raising this number. */
  saveRequest?: number;
}) {
  const { speechApi, onChangedChange } = props;
  const [saved, setSaved] = useState<SpeechDraft | undefined>();
  const [draft, setDraft] = useState<SpeechDraft | undefined>();
  const [results, setResults] = useState<SpeechResults>(
    props.initialResults ?? {},
  );
  const [saving, setSaving] = useState(false);
  const [problem, setProblem] = useState("");
  // The cloud voice keys typed and not saved, by provider name.
  const [keyDrafts, setKeyDrafts] = useState<Record<string, string>>({});
  const voiceList = useVoiceList(speechApi);
  const { voices, companies } = voiceList;
  const { favourites, setFavourite, favouriteProblem } =
    useFavourites(speechApi);
  const speechModels = useSpeechModels(props.bridge, voices, voiceList.reload);

  useEffect(() => {
    let current = true;
    Promise.all([speechApi.settings(), speechApi.devices()]).then(
      ([settings, devices]) => {
        if (!current) return;
        setSaved({ settings, devices });
        setDraft(
          props.initialDraft ?? {
            settings: withSpeechDefaults(settings),
            devices,
          },
        );
      },
    );
    return () => {
      current = false;
    };
  }, [speechApi, props.initialDraft]);

  const typedKeys = companies.filter((one) =>
    keyDrafts[one.providerName]?.trim(),
  );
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

  const setSettings = (next: SpeechDraft["settings"]) =>
    setDraft({ ...draft, settings: next });

  const save = async () => {
    setSaving(true);
    setProblem("");
    try {
      for (const company of typedKeys) {
        const { providerName } = company;
        await speechApi.saveCompanyKey(company, keyDrafts[providerName] ?? "");
        setKeyDrafts((now) => ({ ...now, [providerName]: "" }));
      }
      if (typedKeys.length > 0) await voiceList.reload();
      const savedSettings = await speechApi.saveSettings(settings);
      for (const device of changedDevices(saved.devices, devices)) {
        await speechApi.saveDevice(device);
      }
      setSaved({ settings: savedSettings, devices });
    } catch (error) {
      setProblem(error instanceof Error ? error.message : String(error));
    } finally {
      setSaving(false);
    }
  };

  saveNow.current = save;

  return (
    <div
      className={`relative flex min-w-[0] flex-col gap-4 px-pad ${saveRoom}`}
    >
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
          <TestLine
            off={
              settings.speechToText === saved.settings.speechToText
                ? undefined
                : "Save to test this provider."
            }
            onTest={async () => {
              const heardText = await speechApi.testSpeechToText(
                settings.speechToText,
              );
              setResults((now) => ({ ...now, heardText }));
            }}
            result={
              results.heardText ? `Heard: “${results.heardText}”` : undefined
            }
          />
          <MissingListeningModels
            models={speechModels.models}
            running={speechModels.downloading}
            requesting={speechModels.requesting}
            onDownload={speechModels.download}
          />
        </SettingsLine>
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
              setResults((now) => ({ ...now, voicePlayed: true }));
            }}
            result={results.voicePlayed ? "Played." : undefined}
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
              step={0.05}
              format={percent}
              value={settings.wakeSensitivity}
              onValueChange={(wakeSensitivity) =>
                setSettings({ ...settings, wakeSensitivity })
              }
            />
            <span className="type-label flex justify-between text-text-3">
              <span>Wakes more easily</span>
              <span>Wakes less easily</span>
            </span>
          </SettingsField>
          <TestLine
            onTest={async () => {
              const wakeWoke = await speechApi.testWakeWord(
                settings.wakeSensitivity,
              );
              setResults((now) => ({ ...now, wakeWoke }));
            }}
            result={
              results.wakeWoke === undefined
                ? undefined
                : results.wakeWoke
                  ? "Woke."
                  : "Did not wake."
            }
          />
        </SettingsLine>
        {devices.map((device) => {
          const own = device.wakeSensitivity !== null;
          return (
            <Setting
              key={device.deviceId}
              title={device.deviceName}
              description={
                own ? percent(device.wakeSensitivity ?? 0) : "Household default"
              }
              changed={changedDevices(saved.devices, [device]).length > 0}
            >
              {own ? (
                <Slider
                  className="w-[12rem] shrink-0"
                  aria-label={`${device.deviceName} sensitivity`}
                  min={0}
                  max={1}
                  step={0.05}
                  format={percent}
                  value={device.wakeSensitivity ?? 0}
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

      {problem || favouriteProblem || speechModels.problem ? (
        <p className="type-body m-[0] text-danger">
          {problem || favouriteProblem || speechModels.problem}
        </p>
      ) : null}

      <SaveDock>
        <SaveBar
          changeCount={changeCount}
          saving={saving}
          onDiscard={() => {
            setKeyDrafts({});
            setDraft({
              ...saved,
              settings: withSpeechDefaults(saved.settings),
            });
          }}
          onSave={save}
        />
      </SaveDock>
    </div>
  );
}
