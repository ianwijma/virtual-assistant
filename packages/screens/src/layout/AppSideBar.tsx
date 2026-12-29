import {
  type AllAreasLink,
  Banner,
  FoldedCallCard,
  type FoldedCallCardProps,
  type HeemVersions,
  SideBar,
  type SideBarEntry,
  type SideBarGroup,
  type SideBarPerson,
  type TabArea,
} from "@heem/ui";

export type AppSideBarProps = {
  /** Every area of the app, in order. */
  areas: TabArea[];
  /** The keys of the pinned four, in order. */
  barKeys: string[];
  openKey: string;
  onOpen: (areaKey: string) => void;
  /** Entries after the areas that do something instead of opening an area. */
  links?: AllAreasLink[];
  person?: SideBarPerson;
  rail?: boolean;
  /** The call that runs while another area is open. */
  foldedCall?: Omit<FoldedCallCardProps, "rail">;
  /** What changing the pinned four adds to their group. Left out: they cannot be changed. */
  pinEditing?: Partial<SideBarGroup>;
  /** The version, at the very foot. */
  version?: HeemVersions;
};

const entryOf = (area: TabArea | AllAreasLink): SideBarEntry => ({
  id: area.key,
  label: area.label,
  icon: area.icon,
});

/** The app's side bar from 600: the pinned four, the other areas, the folded call and the person. */
export function AppSideBar({
  areas,
  barKeys,
  openKey,
  onOpen,
  links = [],
  person,
  rail,
  foldedCall,
  pinEditing,
  version,
}: AppSideBarProps) {
  // The rail has no room for a sentence: AppLayout shows it there.
  const linkError = rail ? undefined : links.find((link) => link.error)?.error;
  const pinned = barKeys.flatMap(
    (key) => areas.find((area) => area.key === key) ?? [],
  );
  const rest = areas.filter((area) => !barKeys.includes(area.key));
  return (
    <SideBar
      rail={rail}
      className="h-full"
      selectedId={openKey}
      person={person}
      version={version}
      abovePerson={
        foldedCall || linkError ? (
          <>
            {linkError ? <Banner kind="error">{linkError}</Banner> : null}
            {foldedCall ? <FoldedCallCard {...foldedCall} rail={rail} /> : null}
          </>
        ) : undefined
      }
      groups={[
        {
          id: "pinned",
          label: "Pinned",
          entries: pinned.map(entryOf),
          lineAfter: true,
          ...pinEditing,
        },
        {
          id: "rest",
          label: "All areas",
          entries: [...rest, ...links].map(entryOf),
        },
      ]}
      onSelect={(key) => {
        const link = links.find((one) => one.key === key);
        if (!link) return onOpen(key);
        // A link is no area: it cannot be one of the four.
        if (!link.busy && !pinEditing?.editing) link.onPress();
      }}
    />
  );
}
