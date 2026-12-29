import type { Bridge, HouseholdList } from "@heem/bridge";
import { Banner, ListColumn, TopBar } from "@heem/ui";
import { useEffect, useMemo, useRef, useState } from "react";
import {
  BundledLayoutScreen,
  listDataModel,
  listsDataModel,
  peopleById,
  peopleData,
} from "../../layouts";
import { NarrowPage } from "../layout/NarrowPage";
import type { WidthClass } from "../layout/width";
import { useQuiet } from "../quiet/QuietProvider";
import { columnGroups } from "./columnGroups";
import {
  AnchoredMenu,
  ItemMenuItems,
  ListMenuItems,
  type ListMenuKind,
} from "./ListMenu";
import { NewListSheet } from "./NewListSheet";
import { OpenEntry } from "./OpenEntry";
import { SendSheet } from "./SendSheet";
import { nameOf, ShareSheet } from "./ShareSheet";
import { lineGone, TextSheet } from "./TextSheet";
import { useListActions } from "./useListActions";
import { useListsCopy } from "./useListsCopy";

export type ListsAreaProps = {
  bridge: Bridge;
  /** The time now, in milliseconds. */
  now: number;
  widthClass: WidthClass;
  /** Pin list was chosen: the caller puts the list on the bar. */
  onPin?: (listId: string) => void;
  /** A list to open at first, for a pinned list or a list notice. */
  openListId?: string;
  /**
   * Another list was opened, or none. With it `openListId` is always the open
   * list. Left out, the area keeps that itself.
   */
  onOpenListChange?: (listId: string | undefined) => void;
  /** Whether the page reaches home. "Send to a device" is dimmed without it. */
  connected?: boolean;
  /** Start a new list. Another number asks again. */
  newRequest?: number;
};

/** What the text sheet is changing: a list's name or an item's words. */
type TextTarget =
  | { what: "list"; listId: string }
  | { what: "item"; listId: string; itemId: string };

/** A menu under a held row or a held item, for what the person may do with the list. */
type HeldMenu = { right: string } & (
  | { what: "list"; listId: string }
  | { what: "item"; listId: string; itemId: string }
);

/** Whose the list is and whether the person may change it, to see that it changed. */
const rightOf = (list: HouseholdList | undefined) =>
  list ? `${list.owner} ${list.shared_by_owner} ${list.may_change}` : "";

/**
 * The lists area. On a phone: the entries in their sections, and a touch opens
 * one as a page of its own. On a wide screen: the list column and the open
 * entry beside it. Every write goes to the core's copy through the bridge.
 */
export function ListsArea({
  bridge,
  widthClass,
  onPin,
  openListId,
  onOpenListChange,
  connected = true,
  newRequest,
}: ListsAreaProps) {
  const [shareId, setShareId] = useState<string | undefined>();
  // For the share sheet, when it opens and when home is back while it is open.
  const { lists, people, photos, endedShares } = useListsCopy(
    bridge,
    shareId && `${shareId} ${connected}`,
  );
  // The ends that were shown are forgotten when the person leaves the area.
  const shownEnds = useRef(new Set<string>());
  useEffect(() => {
    const shown = shownEnds.current;
    return () => {
      if (shown.size === 0) return;
      bridge.send("device_copy.ended_shares_seen", { list_ids: [...shown] });
      shown.clear();
    };
  }, [bridge]);
  const [ownOpenId, setOwnOpenId] = useState<string | undefined>(openListId);
  useEffect(() => {
    if (openListId) setOwnOpenId(openListId);
  }, [openListId]);
  const openId = onOpenListChange ? openListId : ownOpenId;
  const setOpenId = onOpenListChange ?? setOwnOpenId;
  const [newOpen, setNewOpen] = useState(false);
  useEffect(() => {
    if (newRequest !== undefined) setNewOpen(true);
  }, [newRequest]);
  const [textTarget, setTextTarget] = useState<TextTarget | undefined>();
  const [textOpen, setTextOpen] = useState(false);
  const [sendId, setSendId] = useState<string | undefined>();
  const [leaveFailed, setLeaveFailed] = useState(false);
  const [held, setHeld] = useState<HeldMenu | undefined>();
  const [listsContent, setListsContent] = useState<HTMLDivElement | null>(null);
  const [entryContent, setEntryContent] = useState<HTMLDivElement | null>(null);

  // From 600 wide with no lists the list column shows too: it has the title
  // that the count of waiting changes sits beside.
  const wide =
    widthClass === "wide" || (widthClass === "rail" && lists.length === 0);
  const { isWaiting, waitingCount } = useQuiet();
  const byId = useMemo(() => peopleById(people, photos), [people, photos]);
  const household = useMemo(() => peopleData(people, photos), [people, photos]);
  const shownId = wide ? (openId ?? lists[0]?.list_id) : openId;
  const open = lists.find((entry) => entry.list_id === shownId);
  // An open list on a phone has the page to itself: no banner is seen there.
  const showsNotices = wide || !open;
  useEffect(() => {
    if (!showsNotices) return;
    for (const { list_id } of endedShares) shownEnds.current.add(list_id);
  }, [showsNotices, endedShares]);

  const actions = useListActions(bridge);
  const { write } = actions;

  const listOf = (listId: string) =>
    lists.find((entry) => entry.list_id === listId);

  const act = (name: string, context: Record<string, unknown>) => {
    const listId = String(context.list_id ?? "");
    const itemId = String(context.item_id ?? "");
    const text = typeof context.text === "string" ? context.text : "";
    switch (name) {
      case "list.open":
        setOpenId(listId);
        break;
      case "list.new":
        setNewOpen(true);
        break;
      case "list.hold":
        setHeld({ what: "list", listId, right: rightOf(listOf(listId)) });
        break;
      case "list.item_toggle":
        actions.toggleItem(listOf(listId), itemId);
        break;
      case "list.item_edit":
        actions.editItem(listId, itemId, text);
        break;
      case "list.item_add":
        actions.addItem(listId, text);
        break;
      case "list.item_hold":
        setHeld({
          what: "item",
          listId,
          itemId,
          right: rightOf(listOf(listId)),
        });
        break;
    }
  };

  const openText = (target: TextTarget) => {
    setTextTarget(target);
    setTextOpen(true);
  };
  const deleteList = (listId: string) => {
    write("device_copy.list_delete", { list_id: listId });
    // With `onOpenListChange` the caller sees that the list is gone.
    if (ownOpenId === listId) setOwnOpenId(undefined);
  };
  // Of a list that somebody shares, the copy names only the person's own share.
  const leave = async (list: HouseholdList) => {
    setLeaveFailed(false);
    const own = list.shared_with[0]?.person_id;
    const reply = own
      ? await bridge
          .request("lists.end_share", {
            list_id: list.list_id,
            person_id: own,
          })
          .catch(() => undefined)
      : undefined;
    setLeaveFailed(reply?.type !== "enrolment.done");
  };
  const menuItems = (list: HouseholdList, kind: ListMenuKind) => (
    <ListMenuItems
      list={list}
      kind={kind}
      connected={connected}
      onRename={() => openText({ what: "list", listId: list.list_id })}
      onTurnInto={() =>
        actions.changeKind(
          list.list_id,
          list.list_kind === "note" ? "checklist" : "note",
        )
      }
      onPin={onPin ? () => onPin(list.list_id) : undefined}
      onMakePrivate={() =>
        write("device_copy.list_make_private", { list_id: list.list_id })
      }
      onShare={() => setShareId(list.list_id)}
      onLeave={() => void leave(list)}
      onSend={() => setSendId(list.list_id)}
      onDelete={() => deleteList(list.list_id)}
    />
  );

  const textSheetList = textTarget ? listOf(textTarget.listId) : undefined;
  const textSheetLine =
    textTarget?.what === "item"
      ? textSheetList?.lines.find((line) => line.item_id === textTarget.itemId)
      : undefined;
  // The last state of that list, for why a line of it cannot be saved any more.
  const lastTextList = useRef(textSheetList);
  if (textSheetList) lastTextList.current = textSheetList;
  const heldList = held ? listOf(held.listId) : undefined;
  // The menu closes with what it hangs under: it holds a copy of that row, which must
  // not stay when the list goes, or when the person may do something else with it.
  const heldStands =
    held !== undefined &&
    heldList !== undefined &&
    rightOf(heldList) === held.right &&
    (held.what === "list" ||
      heldList.lines.some((line) => line.item_id === held.itemId));
  useEffect(() => {
    if (!heldStands) setHeld(undefined);
  }, [heldStands]);

  const sheets = (
    <>
      <NewListSheet
        open={newOpen}
        onClose={() => setNewOpen(false)}
        onCreate={actions.createList}
      />
      <TextSheet
        open={textOpen}
        title={textTarget?.what === "item" ? "Edit item" : "Rename list"}
        fieldLabel={textTarget?.what === "item" ? "Item" : "Name"}
        initial={
          textTarget?.what === "item"
            ? (textSheetLine?.item_text ?? "")
            : (textSheetList?.list_name ?? "")
        }
        onClose={() => setTextOpen(false)}
        gone={
          textTarget ? lineGone(textSheetList, lastTextList.current) : undefined
        }
        onSave={async (words) => {
          if (!textTarget || !textSheetList) return false;
          return textTarget.what === "list"
            ? actions.rename(textTarget.listId, words)
            : actions.saveItemText(textSheetList, textTarget.itemId, words);
        }}
      />
      <SendSheet
        bridge={bridge}
        listId={sendId}
        onClose={() => setSendId(undefined)}
      />
      <ShareSheet
        bridge={bridge}
        // A list that goes to the household, or away, closes its sheet.
        list={lists.find(
          (entry) =>
            entry.list_id === shareId &&
            entry.owner !== undefined &&
            !entry.shared_by_owner,
        )}
        people={byId}
        connected={connected}
        onClose={() => setShareId(undefined)}
      />
    </>
  );

  // The menu has a layer of its own over the whole window.
  const heldMenu = (
    <AnchoredMenu
      find={
        held && heldStands
          ? () =>
              held.what === "item"
                ? (entryContent?.querySelector<HTMLElement>(
                    `[data-item-id="${held.itemId}"]`,
                  ) ?? null)
                : (listsContent?.querySelector<HTMLElement>(
                    `[data-list-id="${held.listId}"]`,
                  ) ?? null)
          : null
      }
      label={held?.what === "item" ? "Item menu" : "List menu"}
      onClose={() => setHeld(undefined)}
    >
      {held?.what === "item" ? (
        <ItemMenuItems
          onEdit={() =>
            openText({
              what: "item",
              listId: held.listId,
              itemId: held.itemId,
            })
          }
          onDelete={() => actions.removeItem(held.listId, held.itemId)}
        />
      ) : heldList ? (
        menuItems(heldList, "row")
      ) : null}
    </AnchoredMenu>
  );

  const told = [
    ...endedShares.map(({ list_id, owner, list_name }) => ({
      id: list_id,
      words: `${nameOf(byId[owner])} stopped sharing “${list_name}” with you.`,
    })),
    ...(leaveFailed
      ? [{ id: "", words: "The list could not be removed. Try again." }]
      : []),
  ];
  const notices =
    told.length > 0 ? (
      <div className="flex flex-col gap-2 pb-3">
        {told.map(({ id, words }) => (
          <Banner key={id}>{words}</Banner>
        ))}
      </div>
    ) : null;

  const entry = open ? (
    <OpenEntry
      sharedBy={open.shared_by_owner ? byId[open.owner ?? ""] : undefined}
      bridge={bridge}
      list={open}
      dataModel={{ ...listDataModel(open, byId, isWaiting) }}
      onAction={act}
      menu={menuItems(open, wide ? "full" : "entry")}
      wide={wide}
      onBack={() => setOpenId(undefined)}
      contentRef={setEntryContent}
    />
  ) : null;

  const page = wide ? (
    <>
      <ListColumn
        title="Lists"
        // An open list shows the count beside its own title.
        waitingCount={open ? undefined : waitingCount}
        groups={columnGroups(lists, household, isWaiting, byId)}
        selectedId={shownId}
        onSelect={setOpenId}
        addLabel="New list"
        onAdd={() => setNewOpen(true)}
        emptyLine="No lists yet."
      />
      <div className="flex h-full min-w-[0] flex-1 flex-col">
        {notices}
        <div className="flex min-h-[0] flex-1">{entry}</div>
      </div>
    </>
  ) : (
    (entry ?? (
      <NarrowPage bar={<TopBar title="Lists" waitingCount={waitingCount} />}>
        {notices}
        <div ref={setListsContent} className="relative">
          <BundledLayoutScreen
            screen="lists"
            bridge={bridge}
            dataModel={{
              ...listsDataModel(lists, household, isWaiting, byId),
            }}
            onAction={act}
          />
        </div>
      </NarrowPage>
    ))
  );
  // One element for both widths: the sheets keep what was typed when a phone
  // is turned or a window gets another size.
  return (
    <div
      className={
        wide
          ? "relative flex h-full min-h-[0] gap-3 p-3"
          : "absolute inset-[0px]"
      }
    >
      {page}
      {sheets}
      {heldMenu}
    </div>
  );
}
