import type { Bridge, HouseholdList } from "@heem/bridge";
import { ListColumn, MenuItem, TopBar } from "@heem/ui";
import { useCallback, useEffect, useMemo, useState } from "react";
import { createPortal } from "react-dom";
import {
  BundledLayoutScreen,
  listDataModel,
  listsDataModel,
  peopleById,
  peopleData,
} from "../../layouts";
import { NarrowPage } from "../layout/NarrowPage";
import type { WidthClass } from "../layout/width";
import { columnGroups } from "./columnGroups";
import { AnchoredMenu, ListMenuItems, type ListMenuKind } from "./ListMenu";
import { NewListSheet } from "./NewListSheet";
import { OpenEntry } from "./OpenEntry";
import { SendSheet } from "./SendSheet";
import { TextSheet } from "./TextSheet";
import { useListsCopy } from "./useListsCopy";

export type ListsAreaProps = {
  bridge: Bridge;
  /** The time now, in milliseconds. */
  now: number;
  widthClass: WidthClass;
  /** Pin list was chosen: the caller puts the list on the bar. */
  onPin: (listId: string) => void;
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
  | { what: "list"; listId: string; anchor: HTMLElement }
  | { what: "item"; listId: string; itemId: string; anchor: HTMLElement };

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

  const wide = widthClass === "wide";
  const byId = useMemo(() => peopleById(people, photos), [people, photos]);
  const household = useMemo(() => peopleData(people, photos), [people, photos]);
  const shownId = wide ? (openId ?? lists[0]?.list_id) : openId;
  const open = lists.find((entry) => entry.list_id === shownId);

  const write = useCallback(
    (type: Parameters<Bridge["send"]>[0], body: unknown) => {
      bridge.send(type, body as never);
    },
    [bridge],
  );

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
      case "list.hold": {
        const anchor = listsContent?.querySelector<HTMLElement>(
          `[data-list-id="${listId}"]`,
        );
        if (anchor) setHeld({ what: "list", listId, anchor });
        break;
      }
      case "list.item_toggle": {
        const line = listOf(listId)?.lines.find(
          (entry) => entry.item_id === itemId,
        );
        if (line) {
          write("device_copy.list_item_change", {
            list_id: listId,
            item_id: itemId,
            ticked: !line.ticked,
          });
        }
        break;
      }
      case "list.item_edit":
        write("device_copy.list_item_change", {
          list_id: listId,
          item_id: itemId,
          item_text: text,
        });
        break;
      case "list.item_add":
        write("device_copy.list_item_add", {
          list_id: listId,
          item_text: text,
        });
        break;
      case "list.item_hold": {
        const anchor = entryContent?.querySelector<HTMLElement>(
          `[data-item-id="${itemId}"]`,
        );
        if (anchor) setHeld({ what: "item", listId, itemId, anchor });
        break;
      }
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
        write("device_copy.list_kind_change", {
          list_id: list.list_id,
          list_kind: list.list_kind === "note" ? "checklist" : "note",
        })
      }
      onPin={() => onPin(list.list_id)}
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
        onSave={(words) => {
          if (textTarget?.what === "list") {
            write("device_copy.list_rename", {
              list_id: textTarget.listId,
              list_name: words,
            });
          } else if (textTarget?.what === "item") {
            write("device_copy.list_item_change", {
              list_id: textTarget.listId,
              item_id: textTarget.itemId,
              item_text: words,
            });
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

  // The menu hangs inside the element that holds the row or the line it is for.
  const heldHost = held?.what === "item" ? entryContent : listsContent;
  const heldMenu = (
    <AnchoredMenu
      anchor={held?.anchor ?? null}
      container={heldHost}
      label={held?.what === "item" ? "Item menu" : "List menu"}
      onClose={() => setHeld(undefined)}
    >
      {held?.what === "item" ? (
        <>
          <MenuItem
            onSelect={() =>
              openText({
                what: "item",
                listId: held.listId,
                itemId: held.itemId,
              })
            }
          >
            Edit
          </MenuItem>
          <MenuItem
            danger
            onSelect={() =>
              write("device_copy.list_item_remove", {
                list_id: held.listId,
                item_id: held.itemId,
              })
            }
          >
            Delete
          </MenuItem>
        </>
      ) : heldList ? (
        menuItems(heldList, "row")
      ) : null}
    </AnchoredMenu>
  );

  const entry = open ? (
    <OpenEntry
      bridge={bridge}
      list={open}
      dataModel={{ ...listDataModel(open, byId) }}
      onAction={act}
      menu={menuItems(open, wide ? "full" : "entry")}
      wide={wide}
      onBack={() => setOpenId(undefined)}
      contentRef={setEntryContent}
    />
  ) : null;

  if (wide) {
    return (
      <div className="relative flex h-full min-h-[0] gap-3 p-3">
        <ListColumn
          title="Lists"
          groups={columnGroups(lists, household)}
          selectedId={shownId}
          onSelect={setOpenId}
          addLabel="New list"
          onAdd={() => setNewOpen(true)}
          emptyLine="No lists yet."
        />
        {entry ?? <div className="flex-1" />}
        {sheets}
        {heldHost ? createPortal(heldMenu, heldHost) : null}
      </div>
    );
  }

  return (
    <div className="absolute inset-[0px]">
      {entry ?? (
        <NarrowPage bar={<TopBar title="Lists" />}>
          <div ref={setListsContent} className="relative">
            <BundledLayoutScreen
              screen="lists"
              bridge={bridge}
              dataModel={{ ...listsDataModel(lists, household) }}
              onAction={act}
            />
          </div>
        </NarrowPage>
      )}
      {sheets}
      {heldHost ? createPortal(heldMenu, heldHost) : null}
    </div>
  );
}
