import {
  Banner,
  Button,
  Field,
  Keys,
  PageHead,
  Setting,
  SettingsGroup,
  SettingsLine,
  saveRoom,
  Toggle,
} from "@heem/ui";
import { type ReactNode, useState } from "react";
import { sharedChordWords } from "./commandKeys";
import { KeyCapture } from "./KeyCapture";
import {
  chordWords,
  keysShown,
  sharesAChord,
  toggleMicrophoneCommand,
} from "./listening";
import { microphoneMissingWords } from "./microphone";
import type { useListening } from "./useListening";

export type ListeningState = ReturnType<typeof useListening>;

/** Says that the microphone is muted, with the way to unmute it. */
export function MutedBanner({
  onUnmute,
  children = "The microphone is muted. Heem hears nothing.",
}: {
  onUnmute: () => void;
  children?: ReactNode;
}) {
  return (
    <Banner
      kind="warning"
      action={
        <Button size="small" onClick={onUnmute}>
          Unmute
        </Button>
      }
    >
      {children}
    </Banner>
  );
}

/** The Listening page of the Voice group. */
export function ListeningPage({
  listening,
  notices,
  talksTo,
  muteKey,
  changeCount = listening.changeCount,
  voiceRecorded,
  onRecordVoice,
}: {
  listening: ListeningState;
  /**
   * Whether this person's voice is recorded. Home listens on after an answer
   * only when it can tell that voice from a television, so without one the page
   * says so. Undefined while not known.
   */
  voiceRecorded?: boolean;
  /** Opens the page "Your voice". The launcher's settings have none: no button. */
  onRecordVoice?: () => void;
  /** What a save of the device's settings left behind. */
  notices?: ReactNode;
  /** The row that says which assistant the key talks to. */
  talksTo?: ReactNode;
  /** The key that mutes, an unsaved one too: a talk key is no part of it. */
  muteKey?: string | null;
  /** The unsaved changes the Save bar counts. Left out: those of listening. */
  changeCount?: number;
}) {
  const [choosing, setChoosing] = useState(false);
  const [refused, setRefused] = useState<string>();
  const { saved, shown } = listening;
  if (!saved || !shown) return null;

  const systemDialog = saved.keyChoice === "systemDialog";
  const addWords = systemDialog ? "Choose in system dialog" : "Add a key";
  const keys = shown.pushToTalkKeys;
  const firstUnregistered = saved.unregisteredKeys[0];
  const choose = (open: boolean) => {
    setRefused(undefined);
    setChoosing(open);
  };
  const addKey = (keyText: string) => {
    if (muteKey && sharesAChord(keyText, muteKey)) {
      setRefused(sharedChordWords(keyText, muteKey));
      return;
    }
    choose(false);
    if (!keys.includes(keyText))
      listening.change({ pushToTalkKeys: [...keys, keyText] });
  };

  return (
    <>
      {saved.muted ? <MutedBanner onUnmute={listening.unmute} /> : null}
      {saved.microphoneMissing ? (
        <Banner kind="warning">{microphoneMissingWords}</Banner>
      ) : null}
      {firstUnregistered ? (
        <Banner
          kind="warning"
          action={
            <Button
              size="small"
              disabled={listening.saving}
              onClick={() => void listening.tryAgain()}
            >
              Try again
            </Button>
          }
        >
          {chordWords(firstUnregistered)} could not be registered. Another app
          may use it. Push-to-talk with this key is off.
        </Banner>
      ) : null}
      {saved.lockStateKnown ? null : (
        <Banner kind="warning">
          This computer’s lock state cannot be read, so it counts as locked.
          Always listening stays off.
        </Banner>
      )}
      {/* Also before Save, so a person sees it as they choose a way to talk. */}
      {voiceRecorded === false &&
      (shown.alwaysListeningOn || keys.length > 0) ? (
        <Banner
          action={
            onRecordVoice ? (
              <Button size="small" onClick={onRecordVoice}>
                Record your voice
              </Button>
            ) : null
          }
        >
          Your voice is not recorded, so Heem stops listening after each answer.
        </Banner>
      ) : null}
      {saved.alwaysListeningOn && saved.pausedBy !== null ? (
        <Banner>
          Always listening is paused: {saved.pausedBy || "another app"} uses the
          microphone.
        </Banner>
      ) : null}
      {saved.alwaysListeningOn && !saved.recordersKnown ? (
        <Banner kind="warning">
          This computer cannot tell whether another app uses the microphone.
          Always listening stays off.
        </Banner>
      ) : null}
      {listening.error ? <Banner kind="error">{listening.error}</Banner> : null}
      {notices}
      <div
        className={`flex min-h-[0] flex-1 flex-col gap-6 overflow-y-auto p-6 ${
          changeCount > 0 ? saveRoom : ""
        }`}
      >
        <PageHead
          path={["Settings", "Voice", "Listening"]}
          title="Listening"
          sentence="How you start talking on this computer. These settings are for this computer only."
        />
        <SettingsGroup
          heading="Push-to-talk"
          sentence={
            systemDialog
              ? "The system’s own shortcut dialog chooses the key."
              : "A shortcut that starts talking from any app."
          }
        >
          {keys.length === 0 ? (
            <Setting
              title="No key set"
              description={
                systemDialog
                  ? "The system asks you which keys to use."
                  : "Choose keys to hold while you talk."
              }
            >
              {choosing ? null : (
                <Button size="small" onClick={() => setChoosing(true)}>
                  {addWords}
                </Button>
              )}
            </Setting>
          ) : (
            keys.map((keyText) => (
              <Setting
                key={keyText}
                title={<Keys keys={keysShown(keyText, saved.systemKeys)} />}
                description="Hold to talk, and let go when you are done. No wake word needed."
                changed={!saved.pushToTalkKeys.includes(keyText)}
              >
                <Button
                  kind="quiet"
                  size="small"
                  onClick={() =>
                    listening.change({
                      pushToTalkKeys: keys.filter((key) => key !== keyText),
                    })
                  }
                >
                  Remove
                </Button>
              </Setting>
            ))
          )}
          {choosing ? (
            <SettingsLine>
              <div className="flex flex-col gap-1">
                <span className="type-label text-text-2">New key</span>
                <KeyCapture onChosen={addKey} onCancel={() => choose(false)} />
                {refused ? (
                  <span role="alert" className="type-caption text-danger">
                    {refused}
                  </span>
                ) : null}
                <span className="type-caption text-text-2">
                  Press the keys you want, then let go.
                </span>
              </div>
            </SettingsLine>
          ) : keys.length > 0 ? (
            <SettingsLine className="items-start">
              <Button size="small" onClick={() => setChoosing(true)}>
                {addWords}
              </Button>
            </SettingsLine>
          ) : null}
          {talksTo}
          <SettingsLine>
            <Field
              label="Command"
              value={toggleMicrophoneCommand}
              hint="Add this command as a shortcut in your desktop’s keyboard settings. Each press turns the microphone on or off."
              readOnly
              copyable
            />
          </SettingsLine>
        </SettingsGroup>
        <SettingsGroup heading="Always listening">
          <Setting
            title="Listen for the wake word"
            description="Whoever says it at this computer counts as you. It listens while this computer is unlocked, and pauses while another app uses the microphone."
            changed={listening.draft.alwaysListeningOn !== undefined}
          >
            <Toggle
              aria-label="Listen for the wake word"
              checked={shown.alwaysListeningOn}
              onCheckedChange={(on) =>
                listening.change({ alwaysListeningOn: on })
              }
            />
          </Setting>
        </SettingsGroup>
      </div>
    </>
  );
}
