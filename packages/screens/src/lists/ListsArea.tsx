import type { Bridge, HouseholdList } from "@heem/bridge";
import { ListColumn, TopBar } from "@heem/ui";
import { useEffect, useMemo, useState } from "react";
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
import { TextSheet } from "./TextSheet";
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
  /** Whether the page reaches home. "Send to a device" is dimmed without it. */
  connected?: boolean;
};

/** What the text sheet is changing: a list's name or an item's words. */
type TextTarget =
  | { what: "list"; listId: string }
  | { what: "item"; listId: string; itemId: string };

/** A menu under a held row or a held item. */
type HeldMenu =
  | { what: "list"; listId: string }
  | { what: "item"; listId: string; itemId: string };

/**
 * The lists area. On a phone: the entries in two sections, and a touch opens
 * one as a page of its own. On a wide screen: the list column and the open
 * entry beside it. Every write goes to the core's copy through the bridge.
 */
export function ListsArea({
  bridge,
  widthClass,
  onPin,
  openListId,
  connected = true,
}: ListsAreaProps) {
  const { lists, people, photos } = useListsCopy(bridge);
  const [openId, setOpenId] = useState<string | undefined>(openListId);
  useEffect(() => {
    if (openListId) setOpenId(openListId);
  }, [openListId]);
  const [newOpen, setNewOpen] = useState(false);
  const [textTarget, setTextTarget] = useState<TextTarget | undefined>();
  const [textOpen, setTextOpen] = useState(false);
  const [sendId, setSendId] = useState<string | undefined>();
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
        setHeld({ what: "list", listId });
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
        setHeld({ what: "item", listId, itemId });
        break;
    }
  };

  const openText = (target: TextTarget) => {
    setTextTarget(target);
    setTextOpen(true);
  };
  const deleteList = (listId: string) => {
    write("device_copy.list_delete", { list_id: listId });
    if (openId === listId) setOpenId(undefined);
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
      onShare={() => write("device_copy.list_share", { list_id: list.list_id })}
      onSend={() => setSendId(list.list_id)}
      onDelete={() => deleteList(list.list_id)}
    />
  );

  const textSheetList = textTarget ? listOf(textTarget.listId) : undefined;
  const textSheetLine =
    textTarget?.what === "item"
      ? textSheetList?.lines.find((line) => line.item_id === textTarget.itemId)
      : undefined;
  const heldList = held ? listOf(held.listId) : undefined;

  const sheets = (
    <>
      <NewListSheet
        open={newOpen}
        onClose={() => setNewOpen(false)}
        onCreate={(listName, listKind, isPrivate) => {
          write("device_copy.list_create", {
            list_name: listName,
            list_kind: listKind,
            private: isPrivate,
          });
          setNewOpen(false);
        }}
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
        gone={textTarget !== undefined && textSheetList === undefined}
        onSave={(words) => {
          if (textTarget?.what === "list") {
            actions.rename(textTarget.listId, words);
          } else if (textTarget?.what === "item" && textSheetList) {
            actions.saveItemText(textSheetList, textTarget.itemId, words);
          }
          setTextOpen(false);
        }}
      />
      <SendSheet
        bridge={bridge}
        listId={sendId}
        onClose={() => setSendId(undefined)}
      />
    </>
  );

  // The menu has a layer of its own over the whole window.
  const heldMenu = (
    <AnchoredMenu
      find={
        held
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

  const entry = open ? (
    <OpenEntry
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
        groups={columnGroups(lists, household, isWaiting)}
        selectedId={shownId}
        onSelect={setOpenId}
        addLabel="New list"
        onAdd={() => setNewOpen(true)}
        emptyLine="No lists yet."
      />
      {entry ?? <div className="flex-1" />}
    </>
  ) : (
    (entry ?? (
      <NarrowPage bar={<TopBar title="Lists" waitingCount={waitingCount} />}>
        <div ref={setListsContent} className="relative">
          <BundledLayoutScreen
            screen="lists"
            bridge={bridge}
            dataModel={{ ...listsDataModel(lists, household, isWaiting) }}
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
