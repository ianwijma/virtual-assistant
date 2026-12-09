import { FeaturePage, type ViewProps } from "./FeaturePage";
import type { FeaturesInterface, FeedbackReports } from "./features";
import { useDraft } from "./useDraft";

// A stub: the next step fills it in.
export function FeedbackView({ draft }: ViewProps<FeedbackReports>) {
  return <p className="type-body">{draft.reports[0]?.title}</p>;
}

export function FeedbackPage(props: { features: FeaturesInterface }) {
  const { features } = props;
  const state = useDraft(features.loadFeedback, features.saveFeedback);
  return (
    <FeaturePage
      path={["Feedback reports"]}
      title="Feedback reports"
      state={state}
    >
      {(draft, onChange) => <FeedbackView draft={draft} onChange={onChange} />}
    </FeaturePage>
  );
}
