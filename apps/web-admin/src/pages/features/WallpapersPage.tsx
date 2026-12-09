import { FeaturePage, type ViewProps } from "./FeaturePage";
import type { FeaturesInterface, WallpaperGalleries } from "./features";
import { useDraft } from "./useDraft";

// A stub: the next step fills it in.
export function WallpapersView({ draft }: ViewProps<WallpaperGalleries>) {
  return <p className="type-body">{draft.galleries[0]?.name}</p>;
}

export function WallpapersPage(props: { features: FeaturesInterface }) {
  const { features } = props;
  const state = useDraft(features.loadWallpapers, features.saveWallpapers);
  return (
    <FeaturePage path={["Wallpapers"]} title="Wallpapers" state={state}>
      {(draft, onChange) => (
        <WallpapersView draft={draft} onChange={onChange} />
      )}
    </FeaturePage>
  );
}
