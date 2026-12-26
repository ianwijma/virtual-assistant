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
} from "@heem/ui";
import { type ReactNode, useState } from "react";
import {
  type CommandName,
  type CommandShortcut,
  commandLines,
  keyUse,
} from "./commandKeys";
import { KeyCapture } from "./KeyCapture";
import { chordWords, keysShown } from "./listening";
import type { CommandKeysState } from "./useCommandKeys";

const words: Record<
  CommandName,
  { title: string; description: string; command: string }
> = {
  open_launcher: {
    title: "Open the launcher",
    description: "Works from any app. Press again to close it.",
    command: "Command that opens the launcher",
  },
  toggle_mute: {
    title: "Mute the microphone",
    description: "Heem hears nothing. Press again to unmute.",
    command: "Command that mutes and unmutes",
  },
};

/** The page of the Shortcuts group: the global keys of the commands. */
export function ShortcutsPage({
  commandKeys,
  pushToTalkKeys,
  notices,
  changeCount = commandKeys.changeCount,
}: {
  commandKeys: CommandKeysState;
  /** The push-to-talk keys, unsaved ones too: a key has one use. */
  pushToTalkKeys: string[];
  /** What a save of the device's settings left behind. */
  notices?: ReactNode;
  /** The unsaved changes the Save bar counts. */
  changeCount?: number;
}) {
  const [choosing, setChoosing] = useState<CommandName>();
  const [refused, setRefused] = useState<string>();
  const { saved, shown, draft } = commandKeys;
  if (!saved || !shown) return null;

  const systemDialog = saved.keyChoice === "systemDialog";
  const listed = shown.filter(
    (shortcut) => saved.canMute || shortcut.commandName !== "toggle_mute",
  );
  const unregistered = saved.shortcuts.filter(
    (shortcut) => shortcut.key && shortcut.registration === "refused",
  );
  const choose = (commandName?: CommandName) => {
    setRefused(undefined);
    setChoosing(commandName);
  };
  const chosen = (commandName: CommandName, key: string) => {
    const use = keyUse(key, commandName, shown, pushToTalkKeys);
    if (use) {
      setRefused(`${chordWords(key)} ${use} already. Choose another key.`);
      return;
    }
    choose();
    commandKeys.change({ [commandName]: key });
  };

  const row = ({ commandName, key, systemKey }: CommandShortcut) => (
    <Setting
      key={commandName}
      title={words[commandName].title}
      description={words[commandName].description}
      changed={draft[commandName] !== undefined}
    >
      <div className="flex flex-wrap items-center justify-end gap-2">
        {key ? (
          <Keys keys={keysShown(key, systemKey ? { [key]: systemKey } : {})} />
        ) : null}
        {choosing === commandName ? null : (
          <Button size="small" onClick={() => choose(commandName)}>
            {key ? "Change" : "Add a key"}
          </Button>
        )}
        {key ? (
          <Button
            kind="quiet"
            size="small"
            onClick={() => {
              choose();
              commandKeys.change({ [commandName]: null });
            }}
          >
            Remove
          </Button>
        ) : null}
      </div>
    </Setting>
  );

  const capture = (commandName: CommandName) => (
    <SettingsLine key={`${commandName}-new`}>
      <div className="flex flex-col gap-1">
        <span className="type-label text-text-2">New key</span>
        <KeyCapture
          onChosen={(key) => chosen(commandName, key)}
          onCancel={() => choose()}
        />
        {refused ? (
          <span role="alert" className="type-caption text-danger">
            {refused}
          </span>
        ) : (
          <span className="type-caption text-text-2">
            Press the keys together, then let go. Use Ctrl, Alt, Shift or Super
            with another key.
          </span>
        )}
      </div>
    </SettingsLine>
  );

  return (
    <>
      {unregistered.map(({ commandName, key }) => (
        <Banner
          key={commandName}
          kind="warning"
          action={
            <Button
              size="small"
              disabled={commandKeys.saving}
              onClick={() => void commandKeys.tryAgain()}
            >
              Try again
            </Button>
          }
        >
          {chordWords(key ?? "")} could not be registered for “
          {words[commandName].title}”.{" "}
          {systemDialog
            ? "Bind the command below in your desktop’s keyboard settings."
            : "Another app may use it."}
        </Banner>
      ))}
      {commandKeys.error ? (
        <Banner kind="error">{commandKeys.error}</Banner>
      ) : null}
      {notices}
      <div
        className={`flex min-h-[0] flex-1 flex-col gap-6 overflow-y-auto p-6 ${
          changeCount > 0 ? saveRoom : ""
        }`}
      >
        <PageHead
          path={["Settings", "Shortcuts"]}
          title="Shortcuts"
          sentence="Keys that work from any app, on this computer only."
        />
        <SettingsGroup
          heading="Keys"
          sentence={
            systemDialog
              ? "The system asks you to confirm a new key."
              : "The push-to-talk key is under Voice."
          }
        >
          {listed.flatMap((shortcut) =>
            choosing === shortcut.commandName
              ? [row(shortcut), capture(shortcut.commandName)]
              : [row(shortcut)],
          )}
        </SettingsGroup>
        <SettingsGroup
          heading="Commands"
          sentence="If a key does not work, add its command as a shortcut in your desktop’s keyboard settings."
        >
          {listed.map(({ commandName }) => (
            <SettingsLine key={commandName}>
              <Field
                label={words[commandName].command}
                value={commandLines[commandName]}
                readOnly
                copyable
              />
            </SettingsLine>
          ))}
        </SettingsGroup>
      </div>
    </>
  );
}
