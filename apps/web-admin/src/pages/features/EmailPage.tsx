import { FeaturePage, type ViewProps } from "./FeaturePage";
import type { EmailSettings, FeaturesInterface } from "./features";
import { useDraft } from "./useDraft";

// A stub: the next step fills it in.
export function EmailView({ draft }: ViewProps<EmailSettings>) {
  return <p className="type-body">{draft.accountAddress}</p>;
}

export function EmailPage(props: { features: FeaturesInterface }) {
  const { features } = props;
  const state = useDraft(features.loadEmail, features.saveEmail);
  return (
    <FeaturePage path={["Email"]} title="Email" state={state}>
      {(draft, onChange) => <EmailView draft={draft} onChange={onChange} />}
    </FeaturePage>
  );
}
