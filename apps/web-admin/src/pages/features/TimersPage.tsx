import { FeaturePage, type ViewProps } from "./FeaturePage";
import type { FeaturesInterface, HouseholdTimers } from "./features";
import { useDraft } from "./useDraft";

// A stub: the next step fills it in.
export function TimersView({ draft }: ViewProps<HouseholdTimers>) {
  return <p className="type-body">{draft.timers[0]?.label}</p>;
}

export function TimersPage(props: { features: FeaturesInterface }) {
  const { features } = props;
  const state = useDraft(features.loadTimers, features.saveTimers);
  return (
    <FeaturePage
      path={["Timers and alarms"]}
      title="Timers and alarms"
      state={state}
    >
      {(draft, onChange) => <TimersView draft={draft} onChange={onChange} />}
    </FeaturePage>
  );
}
