import type { Bridge } from "@heem/bridge";
import {
  Banner,
  Path,
  Select,
  Setting,
  SettingsGroup,
  SettingsLine,
  Toggle,
} from "@heem/ui";
import { useEffect, useState } from "react";
import { DIGEST_SENTENCE, DigestFields } from "../../digest/DigestFields";
import { PageSaveBar } from "../../frame/PageSaveBar";
import { keptTyped, unsavedFields } from "../../typed/keptTyped";
import { useKeptWhileOpen } from "../../typed/useTyped";
import { OWN_SETTINGS } from "./destinations";
import { readOwnSettings, writeOwnSettings } from "./memberCalls";
import {
  changedSettings,
  type OwnSettings,
  ownSettingsOf,
  savedAfterWrite,
} from "./ownSettings";

/** The name of the unsaved settings, kept for the tab. */
export const OWN_SETTINGS_FORM = "panel/member/settings";

/** The title each setting has on the page, for the line about a refused save. */
const TITLES: Record<keyof OwnSettings, string> = {
  approval_reminder_after_answers: "Remind me at the end of an answer",
  approval_reminder_on_silence: "Remind me after silence",
  notification_main_action: "Main action",
  chat_history_advanced_mode: "Advanced history",
  digest_frequency: "Digest email",
  digest_daily_minute: "The time of the digest email",
};
const titleOf = (key: string) => TITLES[key as keyof OwnSettings] ?? key;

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
  // What was changed before the browser loaded the page again.
  const [kept] = useState(() =>
    keptTyped<Partial<OwnSettings>>(OWN_SETTINGS_FORM),
  );
  // Until the page is loaded, what was kept stays kept.
  useKeptWhileOpen(
    OWN_SETTINGS_FORM,
    saved && draft ? unsavedFields(saved, draft) : kept,
  );

  useEffect(() => {
    let current = true;
    readOwnSettings(bridge, person).then(
      (values) => {
        if (!current) return;
        const settings = ownSettingsOf(values);
        setSaved(settings);
        setDraft({ ...settings, ...kept });
      },
      (error: Error) => current && setProblem(error.message),
    );
    return () => {
      current = false;
    };
  }, [bridge, person, kept]);

  if (!saved || !draft) {
    return problem ? <Banner kind="error">{problem}</Banner> : null;
  }
  const changes = changedSettings(saved, draft);
  const isChanged = (key: keyof OwnSettings) => saved[key] !== draft[key];
  const save = () => {
    setSaving(true);
    setProblem("");
    writeOwnSettings(bridge, person, changes).then(
      (denied) => {
        setSaving(false);
        // Written keys become the saved state; refused ones stay as changes.
        setSaved(savedAfterWrite(saved, draft, denied));
        if (denied.length > 0) {
          setProblem(
            `The server did not save: ${denied.map(titleOf).join(", ")}.`,
          );
        }
      },
      (error: Error) => {
        setSaving(false);
        setProblem(error.message);
      },
    );
  };
  const toggle = (key: Switch, description: string) => (
    <Setting
      title={TITLES[key]}
      description={description}
      changed={isChanged(key)}
    >
      <Toggle
        aria-label={TITLES[key]}
        checked={draft[key]}
        onCheckedChange={(on) => setDraft({ ...draft, [key]: on })}
      />
    </Setting>
  );

  return (
    <>
      <Path parts={[OWN_SETTINGS]} />
      <h1 className="type-title">{OWN_SETTINGS}</h1>
      <SettingsGroup heading="Approvals">
        {toggle(
          "approval_reminder_after_answers",
          "When an approval is waiting.",
        )}
        {toggle("approval_reminder_on_silence", "When an approval is waiting.")}
      </SettingsGroup>
      <SettingsGroup heading="Notifications">
        <SettingsLine>
          <Select
            label={TITLES.notification_main_action}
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
      <SettingsGroup heading="Digest email" sentence={DIGEST_SENTENCE}>
        <DigestFields
          choice={draft}
          isChanged={isChanged}
          onChange={(change) => setDraft({ ...draft, ...change })}
        />
      </SettingsGroup>
      <SettingsGroup heading="Chat">
        {toggle(
          "chat_history_advanced_mode",
          "Shows how a screen was composed and which tools were used.",
        )}
      </SettingsGroup>
      <PageSaveBar
        problem={problem}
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
