import { Devices, ListChecks, PencilSimple } from "@heem/assets/icons";
import type { Bridge, HouseholdList } from "@heem/bridge";
import {
  Button,
  CardGoneLine,
  ChecklistView,
  Icon,
  LargeCard,
  NoteView,
  OverWindow,
  Sheet,
  SheetLayer,
  WaitLine,
} from "@heem/ui";
import { useEffect, useMemo, useRef, useState } from "react";
import { listDataModel, listsDataModel, peopleById } from "../../layouts";
import { AnchoredMenu, ItemMenuItems } from "../lists/ListMenu";
import { NoteSheet } from "../lists/NoteSheet";
import { SendSheet } from "../lists/SendSheet";
import { lineGone, TextSheet } from "../lists/TextSheet";
import { useListActions } from "../lists/useListActions";
import { useSharedListsCopy } from "../lists/useListsCopy";
import { useStillThere } from "./useStillThere";

/**
 * A card that points at a list, drawn as what the list really is: a checklist
 * or a note. A touch opens its sheet; changes are sent as the Lists screen
 * sends them.
 */
export function ListEntryCard({
  bridge,
  listId,
  locked,
  large,
}: {
  bridge: Bridge;
  listId: string;
  locked: boolean;
  large: boolean;
}) {
  const { lists, people, photos } = useSharedListsCopy(bridge);
  const list = lists.find((entry) => entry.list_id === listId);
  const presence = useStillThere(list !== undefined);
  const byId = useMemo(() => peopleById(people, photos), [people, photos]);
  const [place, setPlace] = useState<HTMLDivElement | null>(null);
  // While a sheet of it holds words that are not saved, what happens to the
  // list elsewhere does not take that sheet away.
  const [typing, setTyping] = useState(false);
  const drawn = useRef<HouseholdList>(undefined);
  const shown = !typing
    ? list
    : list
      ? { ...list, list_kind: drawn.current?.list_kind ?? list.list_kind }
      : drawn.current;
  drawn.current = shown;
  if (!shown) return presence === "gone" ? <CardGoneLine /> : <WaitLine />;

  const parts = {
    bridge,
    list: shown,
    gone: list === undefined,
    byId,
    locked: locked && !typing,
    large,
    over: place,
    onUnsavedChange: setTyping,
  };
  return (
    <div ref={setPlace} className="flex min-w-[0] flex-col">
      {shown.list_kind === "note" ? (
        <NoteParts {...parts} />
      ) : (
        <ChecklistParts {...parts} />
      )}
    </div>
  );
}

type PartsProps = {
  bridge: Bridge;
  list: HouseholdList;
  /** The list was deleted; a sheet with words in it is still open. */
  gone: boolean;
  /** A sheet holds words that are not saved, or no longer does. */
  onUnsavedChange: (unsaved: boolean) => void;
  byId: ReturnType<typeof peopleById>;
  locked: boolean;
  /** It was asked for: the content of its sheet, in its place. */
  large: boolean;
  over: HTMLElement | null;
};

function NoteParts({
  bridge,
  list,
  gone,
  onUnsavedChange,
  byId,
  locked,
  large,
  over,
}: PartsProps) {
  const actions = useListActions(bridge);
  const [sheet, setSheet] = useState<"read" | "edit">("read");
  const [open, setOpen] = useState(false);
  const [sending, setSending] = useState(false);
  const note = listDataModel(list, byId).notes[0];
  if (!note) return null;
  const last = list.lines[list.lines.length - 1];
  const show = (as: "read" | "edit") => {
    setSheet(as);
    setOpen(true);
  };
  const changedBy = last?.added_by ? byId[last.added_by] : undefined;
  return (
    <>
      {large ? (
        <LargeCard fresh icon={<Icon icon={PencilSimple} />} title={note.title}>
          <NoteView
            inSheet
            title={note.title}
            text={note.text}
            changed={note.changed}
            changedBy={changedBy}
          />
          <div className="flex flex-wrap gap-2">
            {list.may_change ? (
              <Button kind="primary" onClick={() => show("edit")}>
                <Icon icon={PencilSimple} />
                Edit
              </Button>
            ) : null}
            <Button kind="quiet" onClick={() => setSending(true)}>
              <Icon icon={Devices} />
              Send to a device
            </Button>
          </div>
        </LargeCard>
      ) : (
        <NoteView
          plain
          title={note.title}
          text={note.text}
          changed={note.changed}
          onOpen={() => show("read")}
          onEdit={list.may_change ? () => show("edit") : undefined}
          onSend={() => setSending(true)}
        />
      )}
      <OverWindow from={over}>
        <NoteSheet
          open={open && !locked}
          list={list}
          text={note.text}
          changed={note.changed}
          changedBy={changedBy}
          startEditing={sheet === "edit"}
          onClose={() => setOpen(false)}
          gone={gone}
          onUnsavedChange={onUnsavedChange}
          onSave={async (before, edit) => {
            // Somebody else's words never become a note of the person's own.
            if (!list.may_change || (gone && list.shared_by_owner))
              return { saved: false, before, items: edit.items };
            if (!gone) return actions.saveNote(before, edit, list.lines);
            // The new note was made already, by a save that stopped half way.
            return before.list_id === list.list_id
              ? actions.saveAsNew(before, edit)
              : actions.saveNote(before, edit, before.lines);
          }}
          onSend={() => {
            setOpen(false);
            setSending(true);
          }}
        />
        <SendSheet
          bridge={bridge}
          listId={sending && !locked ? list.list_id : undefined}
          onClose={() => setSending(false)}
        />
      </OverWindow>
    </>
  );
}

function ChecklistParts({
  bridge,
  list,
  gone,
  onUnsavedChange,
  byId,
  locked,
  large,
  over,
}: PartsProps) {
  const actions = useListActions(bridge);
  const [open, setOpen] = useState(false);
  const [heldId, setHeldId] = useState<string | undefined>();
  const [editingId, setEditingId] = useState<string | undefined>();
  const [textOpen, setTextOpen] = useState(false);
  const [lines, setLines] = useState<HTMLDivElement | null>(null);
  // The menu of a line closes when the line goes, or may not be changed any more.
  const held =
    !gone &&
    list.may_change &&
    list.lines.some((line) => line.item_id === heldId);
  useEffect(() => {
    if (!held) setHeldId(undefined);
  }, [held]);
  // The same words the Lists screen's row has.
  const { household, shared, private: own } = listsDataModel([list]).lists;
  const row = household[0] ?? shared[0] ?? own[0];
  const model = listDataModel(list, byId);
  const checklist = model.checklists[0] ?? model.read_only_checklists[0];
  if (!row || !checklist) return null;
  const shown = { title: checklist.title, items: checklist.items };
  // A list that is shared to look at takes no touch.
  const items = !list.may_change
    ? shown
    : {
        ...shown,
        onToggle: (itemId: string) => actions.toggleItem(list, itemId),
        onEditItem: (itemId: string, text: string) =>
          actions.editItem(list.list_id, itemId, text),
        onAddItem: (text: string) => actions.addItem(list.list_id, text),
        onHoldItem: setHeldId,
      };
  return (
    <>
      {large ? (
        <div ref={setLines}>
          <ChecklistView open {...items} />
        </div>
      ) : (
        <ChecklistView
          plain
          title={row.title}
          summary={row.summary}
          isPrivate={row.is_private}
          onOpen={() => setOpen(true)}
        />
      )}
      <OverWindow from={over}>
        <SheetLayer
          open={open && !large && !locked}
          onDismiss={() => setOpen(false)}
        >
          <Sheet
            title={
              <>
                <Icon icon={ListChecks} />
                <span className="min-w-[0] flex-1 overflow-hidden text-ellipsis whitespace-nowrap">
                  {row.title}
                </span>
              </>
            }
            onClose={() => setOpen(false)}
          >
            <div ref={setLines}>
              <ChecklistView bare {...items} />
            </div>
          </Sheet>
        </SheetLayer>
        <TextSheet
          open={textOpen && !locked}
          title="Edit item"
          fieldLabel="Item"
          initial={
            list.lines.find((line) => line.item_id === editingId)?.item_text ??
            ""
          }
          onClose={() => setTextOpen(false)}
          gone={lineGone(gone ? undefined : list, list)}
          onUnsavedChange={onUnsavedChange}
          onSave={async (words) =>
            editingId !== undefined &&
            actions.saveItemText(list, editingId, words)
          }
        />
      </OverWindow>
      <AnchoredMenu
        find={
          heldId && held && !locked
            ? () =>
                lines?.querySelector<HTMLElement>(
                  `[data-item-id="${heldId}"]`,
                ) ?? null
            : null
        }
        label="Item menu"
        onClose={() => setHeldId(undefined)}
      >
        {heldId ? (
          <ItemMenuItems
            onEdit={() => {
              setEditingId(heldId);
              setTextOpen(true);
            }}
            onDelete={() => actions.removeItem(list.list_id, heldId)}
          />
        ) : null}
      </AnchoredMenu>
    </>
  );
}
