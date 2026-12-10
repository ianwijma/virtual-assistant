import type { Bridge } from "@heem/bridge";
import {
  Banner,
  Path,
  SaveBar,
  Select,
  Setting,
  SettingsGroup,
  SettingsLine,
  Toggle,
} from "@heem/ui";
import { useEffect, useState } from "react";
import { OWN_SETTINGS } from "./destinations";
import { readOwnSettings, writeOwnSettings } from "./memberCalls";
import {
  changedSettings,
  type OwnSettings,
  ownSettingsOf,
} from "./ownSettings";

const MAIN_ACTIONS = [
  { value: "open", label: "Open" },
  { value: "acknowledge", label: "Acknowledge" },
] as const;

type Switch =
  | "approval_reminder_after_answers"
  | "approval_reminder_on_silence"
  | "chat_history_advanced_mode";

/**
 * A member's own settings: the person scope, read with `settings.read` and
 * saved with the Save bar through `settings.write`. A refused save is shown
 * as an error, and the changes stay to try again.
 */
export function OwnSettingsPage(props: { bridge: Bridge; person: string }) {
  const { bridge, person } = props;
  const [saved, setSaved] = useState<OwnSettings>();
  const [draft, setDraft] = useState<OwnSettings>();
  const [saving, setSaving] = useState(false);
  const [problem, setProblem] = useState("");

  useEffect(() => {
    let current = true;
    readOwnSettings(bridge, person).then(
      (values) => {
        if (!current) return;
        const settings = ownSettingsOf(values);
        setSaved(settings);
        setDraft(settings);
      },
      (error: Error) => current && setProblem(error.message),
    );
    return () => {
      current = false;
    };
  }, [bridge, person]);

  if (!saved || !draft) {
    return problem ? <Banner kind="error">{problem}</Banner> : null;
  }
  const changes = changedSettings(saved, draft);
  const isChanged = (key: keyof OwnSettings) => saved[key] !== draft[key];
  const save = () => {
    setSaving(true);
    setProblem("");
    writeOwnSettings(bridge, person, changes).then(
      () => {
        setSaving(false);
        setSaved(draft);
      },
      (error: Error) => {
        setSaving(false);
        setProblem(error.message);
      },
    );
  };
  const toggle = (key: Switch, title: string, description: string) => (
    <Setting title={title} description={description} changed={isChanged(key)}>
      <Toggle
        aria-label={title}
        checked={draft[key]}
        onCheckedChange={(on) => setDraft({ ...draft, [key]: on })}
      />
    </Setting>
  );

  return (
    <>
      <Path parts={[OWN_SETTINGS]} />
      <h1 className="type-title">{OWN_SETTINGS}</h1>
      {problem ? <Banner kind="error">{problem}</Banner> : null}
      <SettingsGroup heading="Approvals">
        {toggle(
          "approval_reminder_after_answers",
          "Remind me at the end of an answer",
          "When an approval is waiting.",
        )}
        {toggle(
          "approval_reminder_on_silence",
          "Remind me after silence",
          "When an approval is waiting.",
        )}
      </SettingsGroup>
      <SettingsGroup heading="Notifications">
        <SettingsLine>
          <Select
            label="Main action"
            changed={isChanged("notification_main_action")}
            options={MAIN_ACTIONS}
            value={draft.notification_main_action}
            onValueChange={(value) =>
              setDraft({
                ...draft,
                notification_main_action: value as "open" | "acknowledge",
              })
            }
          />
        </SettingsLine>
      </SettingsGroup>
      <SettingsGroup heading="Chat">
        {toggle(
          "chat_history_advanced_mode",
          "Advanced history",
          "Shows how a screen was composed and which tools were used.",
        )}
      </SettingsGroup>
      <SaveBar
        className="sticky bottom-0"
        changeCount={changes.length}
        saving={saving}
        onDiscard={() => {
          setDraft(saved);
          setProblem("");
        }}
        onSave={save}
      />
    </>
  );
}
