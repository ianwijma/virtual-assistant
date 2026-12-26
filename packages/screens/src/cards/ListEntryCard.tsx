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
import { useMemo, useState } from "react";
import { listDataModel, listsDataModel, peopleById } from "../../layouts";
import { AnchoredMenu, ItemMenuItems } from "../lists/ListMenu";
import { NoteSheet } from "../lists/NoteSheet";
import { SendSheet } from "../lists/SendSheet";
import { TextSheet } from "../lists/TextSheet";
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

  if (!list) return presence === "gone" ? <CardGoneLine /> : <WaitLine />;

  const parts = { bridge, list, byId, locked, large, over: place };
  return (
    <div ref={setPlace} className="flex min-w-[0] flex-col">
      {list.list_kind === "note" ? (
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
  byId: ReturnType<typeof peopleById>;
  locked: boolean;
  /** It was asked for: the content of its sheet, in its place. */
  large: boolean;
  over: HTMLElement | null;
};

function NoteParts({ bridge, list, byId, locked, large, over }: PartsProps) {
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
            <Button kind="primary" onClick={() => show("edit")}>
              <Icon icon={PencilSimple} />
              Edit
            </Button>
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
          onEdit={() => show("edit")}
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
          onSave={(before, edit) => actions.saveNote(before, edit, list.lines)}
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
  // The same words the Lists screen's row has.
  const { household, private: own } = listsDataModel([list]).lists;
  const row = household[0] ?? own[0];
  const checklist = listDataModel(list, byId).checklists[0];
  if (!row || !checklist) return null;
  const items = {
    title: checklist.title,
    items: checklist.items,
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
          onSave={(words) => {
            if (editingId) actions.editItem(list.list_id, editingId, words);
            setTextOpen(false);
          }}
        />
      </OverWindow>
      <AnchoredMenu
        find={
          heldId && !locked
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
