import {
  Banner,
  Button,
  Field,
  Select,
  SettingsGrid,
  SettingsGroup,
  SettingsLine,
} from "@heem/ui";
import { TIME_ZONE_NOT_KNOWN } from "../../setup/firstRun";
import { timeIn, timeZoneOptions } from "../../timeZones";
import { FeaturePage, type PageProps, type ViewProps } from "./FeaturePage";
import {
  BUILT_IN_WAY_OF_TALKING,
  type FeaturesInterface,
  type HomeSettings,
} from "./features";
import { useDraft } from "./useDraft";
import { hourOptionsWith } from "./WeekWindows";
import { minuteOfTime, timeOfMinute } from "./weekSchedule";

/** The line under the time zone. */
function zoneLine(timeZone: string): string {
  if (timeZone === "") return "Nothing is set: the assistant thinks it is UTC.";
  const time = timeIn(timeZone);
  return time === undefined
    ? "This browser does not know this time zone."
    : `It is ${time} at home now.`;
}

/** The time at home, and how every assistant without its own words talks. */
export function HomeView({
  draft,
  onChange,
  saved,
  zoneProblem,
}: ViewProps<HomeSettings> & {
  saved: HomeSettings;
  /** Why the server refused the zone in the field, or an empty string. */
  zoneProblem: string;
}) {
  const night = (
    label: string,
    field: "digestNightStartsMinute" | "digestNightEndsMinute",
  ) => {
    const time = timeOfMinute(draft[field]);
    return (
      <Select
        label={label}
        options={hourOptionsWith(time)}
        value={time}
        changed={draft[field] !== saved[field]}
        onValueChange={(value) =>
          onChange({ ...draft, [field]: minuteOfTime(value) })
        }
      />
    );
  };
  return (
    <>
      <SettingsGroup
        heading="Time at home"
        sentence="Alarms, reminders and quiet hours use this. A device that is somewhere else also tells the assistant its own time."
      >
        <SettingsLine>
          <Select
            label="Time zone"
            placeholder="Choose a time zone"
            options={timeZoneOptions(draft.timeZone)}
            value={draft.timeZone || undefined}
            changed={draft.timeZone !== saved.timeZone}
            onValueChange={(timeZone) => onChange({ ...draft, timeZone })}
          />
          {zoneProblem ? (
            <Banner kind="error">{zoneProblem}</Banner>
          ) : (
            <span className="type-label text-text-2">
              {zoneLine(draft.timeZone)}
            </span>
          )}
          {draft.zoneFromDevice && draft.timeZone === saved.timeZone ? (
            <Banner
              action={
                <Button
                  size="small"
                  onClick={() => onChange({ ...draft, zoneFromDevice: false })}
                >
                  Yes, this is right
                </Button>
              }
            >
              Taken from your device. Is this right?
            </Banner>
          ) : null}
        </SettingsLine>
      </SettingsGroup>
      <SettingsGroup
        heading="Digest emails"
        sentence="People who get one every hour get none at night. The first one after it holds everything."
      >
        <SettingsGrid>
          {night("The night starts at", "digestNightStartsMinute")}
          {night("The night ends at", "digestNightEndsMinute")}
        </SettingsGrid>
      </SettingsGroup>
      <SettingsGroup
        heading="How assistants talk"
        sentence="Every assistant follows these words. One assistant can have its own, on its page under Assistants."
      >
        <SettingsLine>
          <Field
            multiline
            label="Way of talking"
            value={draft.wayOfTalking}
            changed={draft.wayOfTalking !== saved.wayOfTalking}
            onValueChange={(wayOfTalking) =>
              onChange({ ...draft, wayOfTalking })
            }
          />
          {draft.wayOfTalking === BUILT_IN_WAY_OF_TALKING ? null : (
            <Button
              kind="quiet"
              onClick={() =>
                onChange({ ...draft, wayOfTalking: BUILT_IN_WAY_OF_TALKING })
              }
            >
              Use Heem's own words
            </Button>
          )}
        </SettingsLine>
      </SettingsGroup>
    </>
  );
}

export function HomePage(props: PageProps<FeaturesInterface>) {
  const { features, onUnsavedChanges } = props;
  const state = useDraft(
    () => features.loadHome(),
    (draft, saved) => features.saveHome(draft, saved),
    "",
    "features/household",
    // Another admin's change of the other field is not taken away.
    true,
  );
  // Shown at the field, not in the save bar.
  const zoneRefused = state.problem === TIME_ZONE_NOT_KNOWN;
  return (
    <FeaturePage
      path={["Household"]}
      title="Household"
      sentence="The time at home, and how your assistants talk."
      state={zoneRefused ? { ...state, problem: "" } : state}
      onUnsavedChanges={onUnsavedChanges}
    >
      {(draft, onChange) => (
        <HomeView
          draft={draft}
          onChange={(next) => {
            if (zoneRefused && next.timeZone !== draft.timeZone) {
              state.clearProblem();
            }
            onChange(next);
          }}
          saved={state.saved ?? draft}
          zoneProblem={zoneRefused ? state.problem : ""}
        />
      )}
    </FeaturePage>
  );
}
