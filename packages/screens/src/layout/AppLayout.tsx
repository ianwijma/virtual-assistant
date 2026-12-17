import {
  AllAreasSheet,
  Backdrop,
  SideBar,
  type SideBarEntry,
  type SideBarPerson,
  type TabArea,
  TabBar,
} from "@heem/ui";
import { type ReactNode, useEffect, useState } from "react";
import { placeInSlot } from "./areas";
import { useWidthClass, type WidthClass } from "./width";

export type AppLayoutProps = {
  /** Every area of the app, in the order the sheet and the side bar list them. */
  areas: TabArea[];
  /** The keys of the four areas on the bar, in order. Set per device. */
  barKeys: string[];
  /** The key of the area that is open. */
  openKey: string;
  onOpen: (areaKey: string) => void;
  /** The four were changed: the new keys in order. */
  onBarChange: (barKeys: string[]) => void;
  /** Areas that get a dot on their button (narrow only). */
  dotKeys?: string[];
  /** Left out, the width of the window decides. */
  widthClass?: WidthClass;
  /** The all-areas sheet is open at first (narrow only). For screenshots. */
  startWithSheetOpen?: boolean;
  /**
   * Put this key on the bar: the slot editing opens, and the slot the person
   * touches takes the key. A new `at` asks again for the same key.
   */
  pinRequest?: { key: string; at: number };
  /** The signed-in person, at the foot of the side bar and the rail. */
  person?: SideBarPerson;
  /** The open area's page. */
  children: ReactNode;
};

const keyOf = (area: TabArea) => area.key;

/**
 * The frame of the app by width. Below 600: the page and the floating tab bar
 * (four chosen areas and All, which opens the sheet of every area). From 600:
 * the side bar, as a rail up to 899, with the four pinned on top, and the page
 * beside it.
 */
export function AppLayout({
  areas,
  barKeys,
  openKey,
  onOpen,
  onBarChange,
  dotKeys = [],
  widthClass: widthClassProp,
  startWithSheetOpen = false,
  pinRequest,
  person,
  children,
}: AppLayoutProps) {
  const measured = useWidthClass();
  const width = widthClassProp ?? measured;
  const [sheetOpen, setSheetOpen] = useState(startWithSheetOpen);
  const [editing, setEditing] = useState(false);
  const [chosenSlot, setChosenSlot] = useState(1);
  // A key waiting for the person to touch the slot it takes.
  const [pendingKey, setPendingKey] = useState<string | undefined>();
  useEffect(() => {
    if (!pinRequest) return;
    setPendingKey(pinRequest.key);
    setChosenSlot(1);
    setEditing(true);
    setSheetOpen(true);
  }, [pinRequest]);
  const chooseSlot = (slot: number) => {
    setChosenSlot(slot);
    if (pendingKey === undefined) return;
    onBarChange(placeInSlot(barKeys, slot, pendingKey));
    setPendingKey(undefined);
    setSheetOpen(false);
    setEditing(false);
  };
  const stopEditing = () => {
    setEditing(false);
    setPendingKey(undefined);
  };

  const byKey = new Map(areas.map((area) => [area.key, area]));
  const barAreas = barKeys
    .map((key) => byKey.get(key))
    .filter((area): area is TabArea => area !== undefined);

  const closeSheet = () => {
    setSheetOpen(false);
    stopEditing();
  };

  if (width === "narrow") {
    const tabAreas = barAreas.map((area) => ({
      ...area,
      dot: dotKeys.includes(area.key) && area.key !== openKey,
    }));
    return (
      <Backdrop className="relative h-dvh overflow-hidden">
        <div className="absolute inset-[0px] overflow-y-auto pb-[calc(var(--s-16)+var(--s-8))]">
          {children}
        </div>
        <div
          className={`absolute inset-x-2 bottom-3 ${editing ? "z-[6]" : "z-[3]"}`}
        >
          <TabBar
            areas={tabAreas}
            openKey={openKey}
            allOpen={sheetOpen}
            editing={editing}
            chosenSlot={chosenSlot}
            onChooseSlot={chooseSlot}
            onOpen={(area) => {
              closeSheet();
              onOpen(area.key);
            }}
            onOpenAll={() => (sheetOpen ? closeSheet() : setSheetOpen(true))}
          />
        </div>
        {sheetOpen ? (
          <AllAreasSheet
            areas={areas}
            barKeys={barKeys}
            editing={editing}
            chosenSlot={chosenSlot}
            chosenKey={barKeys[chosenSlot - 1]}
            onClose={closeSheet}
            onEdit={() => {
              setChosenSlot(1);
              setEditing(true);
            }}
            onDone={stopEditing}
            onChoose={(area) => {
              if (editing) {
                onBarChange(placeInSlot(barKeys, chosenSlot, area.key));
                return;
              }
              closeSheet();
              onOpen(area.key);
            }}
          />
        ) : null}
      </Backdrop>
    );
  }

  const entryOf = (area: TabArea): SideBarEntry => ({
    id: area.key,
    label: area.label,
    icon: area.icon,
  });
  const rest = areas.filter((area) => !barKeys.includes(area.key));
  return (
    <Backdrop className="flex h-dvh gap-3 overflow-hidden p-3">
      <SideBar
        rail={width === "rail"}
        className="h-full"
        selectedId={openKey}
        person={person}
        groups={[
          {
            id: "pinned",
            label: "Pinned",
            entries: barAreas.map(entryOf),
            lineAfter: true,
            editLabel: "Change the four",
            onEdit: () => {
              setChosenSlot(1);
              setEditing(true);
            },
            editing,
            onDone: stopEditing,
            chosenSlot,
            onChooseSlot: chooseSlot,
          },
          {
            id: "rest",
            label: "All areas",
            entries: rest.map(entryOf),
          },
        ]}
        onSelect={(areaKey) => {
          if (editing) {
            // Changing the four: an area of the other group goes in the chosen slot.
            if (rest.map(keyOf).includes(areaKey)) {
              onBarChange(placeInSlot(barKeys, chosenSlot, areaKey));
            }
            return;
          }
          onOpen(areaKey);
        }}
      />
      <div className="min-w-[0] flex-1 overflow-y-auto rounded-lg bg-bg">
        {children}
      </div>
    </Backdrop>
  );
}
