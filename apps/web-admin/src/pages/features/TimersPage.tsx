import { Alarm, Bell, Timer } from "@heem/assets/icons";
import { Avatar, EmptyLine, Icon, Row, SettingsGroup } from "@heem/ui";
import { FeaturePage, type PageProps } from "./FeaturePage";
import type {
  FeaturesInterface,
  HouseholdTimer,
  HouseholdTimers,
} from "./features";
import { useDraft } from "./useDraft";

/** The kinds, in the order they are shown. */
const KINDS = {
  timer: { title: "Timer", icon: Timer },
  alarm: { title: "Alarm", icon: Alarm },
  reminder: { title: "Reminder", icon: Bell },
};
const KIND_ORDER = Object.keys(KINDS);

/** Those of nobody in particular first, then by kind. */
function inOrder(timers: HouseholdTimer[]): HouseholdTimer[] {
  const place = (timer: HouseholdTimer) =>
    (timer.personName === "" ? 0 : KIND_ORDER.length) +
    KIND_ORDER.indexOf(timer.kind);
  return [...timers].sort((a, b) => place(a) - place(b));
}

function reminderWords(count: number): string {
  if (count === 0) return "No reminders";
  return count === 1 ? "1 reminder" : `${count} reminders`;
}

/** What is set: timers and alarms by name, a person's reminders as a number. */
export function TimersView({ household }: { household: HouseholdTimers }) {
  return (
    <>
      <SettingsGroup
        heading="Household"
        sentence="Every timer and alarm, and the reminders of nobody in particular."
      >
        {household.timers.length === 0 ? (
          <EmptyLine>Nothing set</EmptyLine>
        ) : (
          inOrder(household.timers).map((timer) => {
            const { title, icon } = KINDS[timer.kind];
            return (
              <Row
                key={timer.timerKey}
                leading={<Icon icon={icon} />}
                title={timer.label || `${title} without a name`}
                wrapTitle
                description={timer.personName || undefined}
                dimmed={!timer.switchedOn}
                end={
                  <span className="type-body text-text-2">
                    {timer.switchedOn ? title : `${title}, off`}
                  </span>
                }
              />
            );
          })
        )}
      </SettingsGroup>
      <SettingsGroup heading="People">
        {household.people.map((person) => (
          <Row
            key={person.personKey}
            leading={
              <Avatar name={person.personName}>
                {person.personName.slice(0, 1).toUpperCase()}
              </Avatar>
            }
            title={person.personName}
            description={reminderWords(person.reminderCount)}
          />
        ))}
      </SettingsGroup>
    </>
  );
}

export function TimersPage({ features }: PageProps<FeaturesInterface>) {
  // Nothing is changed here, so there is nothing to save.
  const state = useDraft(
    () => features.loadTimers(),
    async (household) => household,
  );
  return (
    <FeaturePage
      path={["Timers"]}
      title="Timers"
      sentence="What is set now. A person’s reminders are counted here, never shown."
      state={state}
    >
      {(household) => <TimersView household={household} />}
    </FeaturePage>
  );
}
