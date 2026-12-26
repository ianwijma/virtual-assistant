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
import {
  type KeyboardEvent,
  type ReactNode,
  useEffect,
  useRef,
  useState,
} from "react";
import {
  chordShown,
  chordWords,
  heldKeys,
  keysShown,
  keyTextOf,
  toggleMicrophoneCommand,
} from "./listening";
import type { useListening } from "./useListening";

export type ListeningState = ReturnType<typeof useListening>;

/**
 * The field that waits for keys: it shows the keys held, and when all are
 * released a chord with a modifier and one other key, or F1 to F24 alone, is
 * handed on. Any other chord is ignored and the field keeps waiting.
 */
function KeyCapture({
  onChosen,
  onCancel,
}: {
  onChosen: (keyText: string) => void;
  onCancel: () => void;
}) {
  const field = useRef<HTMLDivElement>(null);
  const down = useRef(new Set<string>());
  const chord = useRef<string | null>(null);
  const [held, setHeld] = useState<string[]>([]);

  useEffect(() => field.current?.focus(), []);

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    event.preventDefault();
    event.stopPropagation();
    if (event.key === "Escape") return onCancel();
    down.current.add(event.code);
    const { modifiers, key } = heldKeys(event);
    const text = keyTextOf(event);
    if (text) chord.current = text;
    setHeld(chordShown([...modifiers, ...(key ? [key] : [])].join("+")));
  };

  const onKeyUp = (event: KeyboardEvent<HTMLDivElement>) => {
    event.preventDefault();
    down.current.delete(event.code);
    if (down.current.size > 0) return;
    const text = chord.current;
    chord.current = null;
    setHeld([]);
    if (text) onChosen(text);
  };

  return (
    <div className="flex items-center gap-2">
      {/* biome-ignore lint/a11y/useSemanticElements: it shows keys, which an input cannot */}
      <div
        ref={field}
        tabIndex={0}
        role="textbox"
        aria-label="New key"
        onKeyDown={onKeyDown}
        onKeyUp={onKeyUp}
        className="flex h-control-sm min-w-[0] flex-1 items-center rounded-sm border border-line border-solid bg-control px-2 type-body text-text outline-solid outline-accent outline-focus outline-offset-focus"
      >
        {held.length > 0 ? <Keys keys={held} /> : null}
      </div>
      <Button size="small" onClick={onCancel}>
        Cancel
      </Button>
    </div>
  );
}

/** The Listening page of the Voice group. */
export function ListeningPage({
  listening,
  notices,
  talksTo,
  changeCount = listening.changeCount,
  voiceRecorded,
  onRecordVoice,
}: {
  listening: ListeningState;
  /**
   * Whether this person's voice is recorded. Always listening answers only that
   * voice, so without one the page warns. Undefined while not known.
   */
  voiceRecorded?: boolean;
  /** Opens the page "Your voice". The launcher's settings have none: no button. */
  onRecordVoice?: () => void;
  /** What a save of the device's settings left behind. */
  notices?: ReactNode;
  /** The row that says which assistant the key talks to. */
  talksTo?: ReactNode;
  /** The unsaved changes the Save bar counts. Left out: those of listening. */
  changeCount?: number;
}) {
  const [choosing, setChoosing] = useState(false);
  const { saved, shown } = listening;
  if (!saved || !shown) return null;

  const systemDialog = saved.keyChoice === "systemDialog";
  const addWords = systemDialog ? "Choose in system dialog" : "Add a key";
  const keys = shown.pushToTalkKeys;
  const firstUnregistered = saved.unregisteredKeys[0];
  const addKey = (keyText: string) => {
    setChoosing(false);
    if (!keys.includes(keyText))
      listening.change({ pushToTalkKeys: [...keys, keyText] });
  };

  return (
    <>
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
      {/* Also before Save, so a person sees it as they turn it on. */}
      {shown.alwaysListeningOn && voiceRecorded === false ? (
        <Banner
          kind="warning"
          action={
            onRecordVoice ? (
              <Button size="small" onClick={onRecordVoice}>
                Record your voice
              </Button>
            ) : null
          }
        >
          Your voice is not recorded, so the wake word does not work here.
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
                description="Hold to talk. Say the wake word while you hold it."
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
                <KeyCapture
                  onChosen={addKey}
                  onCancel={() => setChoosing(false)}
                />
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
            title="Listen for my voice"
            description="The wake word works for your voice only. It listens while this computer is unlocked, and pauses while another app uses the microphone."
            changed={listening.draft.alwaysListeningOn !== undefined}
          >
            <Toggle
              aria-label="Listen for my voice"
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
