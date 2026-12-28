import {
  type AllAreasLink,
  AllAreasSheet,
  Backdrop,
  Banner,
  FoldedCall,
  type FoldedCallCardProps,
  type HeemVersions,
  type SideBarPerson,
  type TabArea,
  TabBar,
} from "@heem/ui";
import {
  type CSSProperties,
  type ReactNode,
  useCallback,
  useEffect,
  useState,
} from "react";
import { createPortal } from "react-dom";
import { QuietFramed } from "../quiet/QuietProvider";
import { QuietTop } from "../quiet/QuietTop";
import { AppSideBar } from "./AppSideBar";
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
  /**
   * The all-areas sheet is open (narrow only). Given, the owner of this prop
   * decides; left out, the layout keeps it itself.
   */
  sheetOpen?: boolean;
  /** The sheet asks to open or close. */
  onSheetOpenChange?: (open: boolean) => void;
  /**
   * Tiles after the areas in the all-areas sheet, and entries at the end of
   * the side bar. A link does something instead of opening an area; it cannot
   * be put on the bar.
   */
  links?: AllAreasLink[];
  /** The signed-in person, at the foot of the side bar and the rail. */
  person?: SideBarPerson;
  /**
   * Whether the pinned four can be changed: the pencil of the side bar, or
   * Edit in the sheet of all areas. Default true. A household tablet has none: an admin sets its four.
   */
  pinsChangeable?: boolean;
  /**
   * The small row of what plays: under the page, or just above the tab bar. It
   * has a place of its own, so the page gets less room and nothing is covered.
   */
  playingRow?: ReactNode;
  /**
   * The call that runs while this area is open: a card in the side bar above
   * the person, or a row above the tab bar (narrow).
   */
  foldedCall?: Omit<FoldedCallCardProps, "rail">;
  /** The version, at the foot of the side bar and of the all-areas sheet. */
  version?: HeemVersions;
  /** The open area's page. */
  children: ReactNode;
};

// How high a row over the tab bar is, with its gap: the small playing row, and
// the folded call (its face with the padding and the border).
const playingRoom = " + var(--row-h) + var(--s-4)";
const foldedCallRoom = " + var(--s-10) + var(--s-1) + var(--s-6) + 2px";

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
  sheetOpen: sheetOpenProp,
  onSheetOpenChange,
  links,
  person,
  pinsChangeable = true,
  playingRow,
  foldedCall,
  version,
  children,
}: AppLayoutProps) {
  const measured = useWidthClass();
  const width = widthClassProp ?? measured;
  const [sheetOpenLocal, setSheetOpenLocal] = useState(startWithSheetOpen);
  const sheetOpen = sheetOpenProp ?? sheetOpenLocal;
  const setSheetOpen = (open: boolean) => {
    if (sheetOpenProp === undefined) setSheetOpenLocal(open);
    onSheetOpenChange?.(open);
  };
  const [editing, setEditing] = useState(false);
  const [chosenSlot, setChosenSlot] = useState(1);
  // A key waiting for the person to touch the slot it takes.
  const [pendingKey, setPendingKey] = useState<string | undefined>();
  useEffect(() => {
    if (!pinRequest || !pinsChangeable) return;
    setPendingKey(pinRequest.key);
    setChosenSlot(1);
    setEditing(true);
    setSheetOpen(true);
  }, [pinRequest, pinsChangeable]);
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

  // A sheet closed from outside (the phone's back) ends the changing too.
  useEffect(() => {
    if (sheetOpenProp === false) {
      setEditing(false);
      setPendingKey(undefined);
    }
  }, [sheetOpenProp]);

  const byKey = new Map(areas.map((area) => [area.key, area]));
  const barAreas = barKeys
    .map((key) => byKey.get(key))
    .filter((area): area is TabArea => area !== undefined);

  const closeSheet = () => {
    setSheetOpen(false);
    stopEditing();
  };

  // The page is drawn in an element of its own, which the frame of the width
  // now takes in. So it goes along when a phone is turned or a window gets
  // another size, with what was typed in it, where a new page would be empty.
  const [pageHost] = useState(() => {
    const host = document.createElement("div");
    host.className = "contents";
    return host;
  });
  const placePage = useCallback(
    (place: HTMLDivElement | null) => {
      place?.append(pageHost);
    },
    [pageHost],
  );
  const page = createPortal(
    <QuietFramed drawn={width !== "narrow"}>{children}</QuietFramed>,
    pageHost,
    // The same one in both frames below.
    "page",
  );

  if (width === "narrow") {
    const tabAreas = barAreas.map((area) => ({
      ...area,
      dot: dotKeys.includes(area.key) && area.key !== openKey,
    }));
    return (
      <Backdrop className="relative h-[calc(100dvh-var(--away-bar-h,0px))] overflow-hidden [--bar-safe:var(--safe-bottom,0px)]">
        <div
          ref={placePage}
          className="absolute inset-[0px] overflow-y-auto pt-[var(--safe-top,0px)] pr-[var(--safe-right,0px)] pb-[calc(var(--s-16)+var(--s-8)+var(--safe-bottom,0px))] pl-[var(--safe-left,0px)]"
          // Every narrow page keeps clear of the system bar by this one
          // variable, so the room of the rows is added to it.
          style={
            playingRow || foldedCall
              ? ({
                  "--safe-bottom": `calc(var(--bar-safe)${playingRow ? playingRoom : ""}${foldedCall ? foldedCallRoom : ""})`,
                } as CSSProperties)
              : undefined
          }
        />
        <div
          className={`absolute flex flex-col gap-2 right-[calc(0.5rem+var(--safe-right,0px))] bottom-[calc(0.75rem+var(--safe-bottom,0px))] left-[calc(0.5rem+var(--safe-left,0px))] ${editing ? "z-[6]" : "z-[3]"}`}
        >
          {/* While the bar is changed it stands over the sheet of all areas,
              and the rows would cover that sheet's tiles. */}
          {editing ? null : playingRow}
          {foldedCall && !editing ? <FoldedCall {...foldedCall} /> : null}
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
          // No z-index here: the sheet layer keeps its place in the stack.
          // The layer covers the whole screen, so the dimming reaches under the
          // system bars; only the sheet keeps clear of them, by padding.
          <div className="absolute inset-[0px]">
            <AllAreasSheet
              className="pt-[var(--safe-top,0px)]!"
              version={version}
              areas={areas}
              links={links}
              barKeys={barKeys}
              editing={editing}
              chosenSlot={chosenSlot}
              chosenKey={barKeys[chosenSlot - 1]}
              onClose={closeSheet}
              changeable={pinsChangeable}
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
          </div>
        ) : null}
        {page}
      </Backdrop>
    );
  }

  const linkError = links?.find((link) => link.error)?.error;
  return (
    <Backdrop className="flex h-[calc(100dvh-var(--away-bar-h,0px))] gap-3 overflow-hidden pt-[calc(0.75rem+var(--safe-top,0px))] pr-[calc(0.75rem+var(--safe-right,0px))] pb-[calc(0.75rem+var(--safe-bottom,0px))] pl-[calc(0.75rem+var(--safe-left,0px))]">
      <AppSideBar
        areas={areas}
        barKeys={barKeys}
        openKey={openKey}
        links={links}
        person={person}
        rail={width === "rail"}
        version={version}
        foldedCall={foldedCall}
        pinEditing={
          pinsChangeable
            ? {
                editLabel: "Change the four",
                onEdit: () => {
                  setChosenSlot(1);
                  setEditing(true);
                },
                editing,
                onDone: stopEditing,
                chosenSlot,
                onChooseSlot: chooseSlot,
              }
            : undefined
        }
        onOpen={(areaKey) => {
          if (editing) {
            // Changing the four: an area of the other group goes in the chosen slot.
            if (!barKeys.includes(areaKey)) {
              onBarChange(placeInSlot(barKeys, chosenSlot, areaKey));
            }
            return;
          }
          onOpen(areaKey);
        }}
      />
      <div className="flex min-w-[0] flex-1 flex-col gap-3">
        <QuietTop />
        {width === "rail" && linkError ? (
          <Banner kind="error">{linkError}</Banner>
        ) : null}
        {/* `relative`: a page that fills its place, as those of a phone do in
            a rail's width, fills this one and not the whole window. The frame
            keeps clear of the system bars already, and has no tab bar. */}
        <div
          ref={placePage}
          className="relative min-h-[0] flex-1 overflow-y-auto rounded-lg bg-bg [--safe-bottom:0px] [--safe-left:0px] [--safe-right:0px] [--safe-top:0px] [--tab-bar-room:var(--s-3)]"
        />
        {playingRow}
      </div>
      {page}
    </Backdrop>
  );
}
