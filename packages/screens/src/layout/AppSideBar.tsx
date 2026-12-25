import {
  FoldedCallCard,
  type FoldedCallCardProps,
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
  person?: SideBarPerson;
  rail?: boolean;
  /** The call that runs while another area is open. */
  foldedCall?: Omit<FoldedCallCardProps, "rail">;
  /** What changing the pinned four adds to their group. Left out: they cannot be changed. */
  pinEditing?: Partial<SideBarGroup>;
};

const entryOf = (area: TabArea): SideBarEntry => ({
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
  person,
  rail,
  foldedCall,
  pinEditing,
}: AppSideBarProps) {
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
      abovePerson={
        foldedCall ? <FoldedCallCard {...foldedCall} rail={rail} /> : undefined
      }
      groups={[
        {
          id: "pinned",
          label: "Pinned",
          entries: pinned.map(entryOf),
          lineAfter: true,
          ...pinEditing,
        },
        { id: "rest", label: "All areas", entries: rest.map(entryOf) },
      ]}
      onSelect={onOpen}
    />
  );
}
