import { FeaturePage, type ViewProps } from "./FeaturePage";
import type { ClipboardDefaults, FeaturesInterface } from "./features";
import { useDraft } from "./useDraft";

// A stub: the next step fills it in.
export function ClipboardView({ draft }: ViewProps<ClipboardDefaults>) {
  return <p className="type-body">{draft.sizeLimitMegabytes} MB</p>;
}

export function ClipboardPage(props: { features: FeaturesInterface }) {
  const { features } = props;
  const state = useDraft(features.loadClipboard, features.saveClipboard);
  return (
    <FeaturePage path={["Clipboard"]} title="Clipboard" state={state}>
      {(draft, onChange) => <ClipboardView draft={draft} onChange={onChange} />}
    </FeaturePage>
  );
}
