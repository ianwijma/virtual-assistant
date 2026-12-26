import {
  Banner,
  Button,
  Field,
  Select,
  SettingsGroup,
  SettingsLine,
} from "@heem/ui";
import { timeIn, timeZoneOptions } from "../../timeZones";
import { FeaturePage, type PageProps, type ViewProps } from "./FeaturePage";
import {
  BUILT_IN_WAY_OF_TALKING,
  type FeaturesInterface,
  type HomeSettings,
} from "./features";
import { useDraft } from "./useDraft";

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
}: ViewProps<HomeSettings> & { saved: HomeSettings }) {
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
          <span className="type-label text-text-2">
            {zoneLine(draft.timeZone)}
          </span>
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
  return (
    <FeaturePage
      path={["Household"]}
      title="Household"
      sentence="The time at home, and how your assistants talk."
      state={state}
      onUnsavedChanges={onUnsavedChanges}
    >
      {(draft, onChange) => (
        <HomeView
          draft={draft}
          onChange={onChange}
          saved={state.saved ?? draft}
        />
      )}
    </FeaturePage>
  );
}
