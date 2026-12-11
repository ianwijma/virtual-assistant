import { Field, List, Row, SettingsGroup, Toggle } from "@heem/ui";
import { FeaturePage, type PageProps, type ViewProps } from "./FeaturePage";
import type {
  FeaturesInterface,
  HouseholdTimer,
  HouseholdTimers,
} from "./features";
import { useDraft } from "./useDraft";

/** The household's timers and alarms: switch an alarm on or off, rename it. */
export function TimersView({
  draft,
  onChange,
  saved,
  readOnly = false,
}: ViewProps<HouseholdTimers> & {
  /** What the server holds: the accessible names use the saved labels. */
  saved?: HouseholdTimers;
  /** The server has no message to change them: show, do not edit. */
  readOnly?: boolean;
}) {
  // A label being typed (or cleared) does not rename the controls.
  const nameOf = (alarm: HouseholdTimer) =>
    saved?.timers.find((one) => one.timerKey === alarm.timerKey)?.label ||
    alarm.label ||
    alarm.setFor;
  const changeTimer = (timerKey: string, change: Partial<HouseholdTimer>) =>
    onChange({
      timers: draft.timers.map((timer) =>
        timer.timerKey === timerKey ? { ...timer, ...change } : timer,
      ),
    });
  const alarms = draft.timers.filter((timer) => timer.kind === "alarm");
  const timers = draft.timers.filter((timer) => timer.kind === "timer");
  return (
    <>
      <SettingsGroup
        heading="Alarms"
        sentence={
          readOnly
            ? "The alarms that are set."
            : "Switch an alarm off or rename it."
        }
      >
        {alarms.length === 0 ? (
          <p className="type-body text-text-2">No alarms are set.</p>
        ) : (
          <List>
            {alarms.map((alarm) => (
              <Row
                key={alarm.timerKey}
                dimmed={!alarm.enabled}
                title={
                  readOnly ? (
                    alarm.label || alarm.setFor
                  ) : (
                    <Field
                      aria-label={`Name of the alarm ${nameOf(alarm)}`}
                      value={alarm.label}
                      onValueChange={(label) =>
                        changeTimer(alarm.timerKey, { label })
                      }
                    />
                  )
                }
                description={`${alarm.setFor}, ${alarm.personName} on ${alarm.deviceName}`}
                end={
                  readOnly ? undefined : (
                    <Toggle
                      aria-label={`Alarm ${nameOf(alarm)}`}
                      checked={alarm.enabled}
                      onCheckedChange={(enabled) =>
                        changeTimer(alarm.timerKey, { enabled })
                      }
                    />
                  )
                }
              />
            ))}
          </List>
        )}
      </SettingsGroup>
      <SettingsGroup heading="Timers" sentence="Timers that are running now.">
        {timers.length === 0 ? (
          <p className="type-body text-text-2">No timers are running.</p>
        ) : (
          <List>
            {timers.map((timer) => (
              <Row
                key={timer.timerKey}
                title={timer.label}
                description={`${timer.setFor}, ${timer.personName} on ${timer.deviceName}`}
              />
            ))}
          </List>
        )}
      </SettingsGroup>
    </>
  );
}

export function TimersPage(props: PageProps<FeaturesInterface>) {
  const { features, onUnsavedChanges } = props;
  const state = useDraft(
    () => features.loadTimers(),
    (timers) => features.saveTimers(timers),
  );
  return (
    <FeaturePage
      path={["Timers and alarms"]}
      title="Timers and alarms"
      sentence="The timers and alarms of the household."
      state={state}
      onUnsavedChanges={onUnsavedChanges}
    >
      {(draft, onChange) => (
        <TimersView
          draft={draft}
          onChange={onChange}
          saved={state.saved}
          readOnly={!features.canEdit.timers}
        />
      )}
    </FeaturePage>
  );
}
