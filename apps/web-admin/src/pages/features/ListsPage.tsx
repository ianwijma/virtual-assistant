import { FeaturePage, type ViewProps } from "./FeaturePage";
import type { FeaturesInterface, HouseholdLists } from "./features";
import { useDraft } from "./useDraft";

// A stub: the next step fills it in.
export function ListsView({ draft }: ViewProps<HouseholdLists>) {
  return <p className="type-body">{draft.lists[0]?.name}</p>;
}

export function ListsPage(props: { features: FeaturesInterface }) {
  const { features } = props;
  const state = useDraft(features.loadLists, features.saveLists);
  return (
    <FeaturePage path={["Lists"]} title="Lists" state={state}>
      {(draft, onChange) => <ListsView draft={draft} onChange={onChange} />}
    </FeaturePage>
  );
}
