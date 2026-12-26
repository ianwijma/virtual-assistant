import { Button, Field, Select, SettingsGroup, SettingsLine } from "@heem/ui";
import { timeIn, timeZoneOptions } from "../../timeZones";
import { FeaturePage, type PageProps, type ViewProps } from "./FeaturePage";
import {
  BUILT_IN_WAY_OF_TALKING,
  type FeaturesInterface,
  type HomeSettings,
} from "./features";
import { useDraft } from "./useDraft";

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
            {draft.timeZone === ""
              ? "Nothing is set: the assistant thinks it is UTC."
              : `It is ${timeIn(draft.timeZone)} at home now.`}
          </span>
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
    (draft) => features.saveHome(draft),
    "",
    "features/household",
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
