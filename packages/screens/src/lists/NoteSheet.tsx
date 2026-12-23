import { Check, Devices, PencilSimple } from "@heem/assets/icons";
import type { HouseholdList } from "@heem/bridge";
import {
  Button,
  type ChecklistItemPerson,
  Field,
  Icon,
  NoteView,
  Segmented,
  Sheet,
  SheetLayer,
} from "@heem/ui";
import { useState } from "react";

export type NoteSheetProps = {
  open: boolean;
  list: HouseholdList;
  /** The note's lines, one under the other. */
  text: string;
  /** Who changed it last and when. */
  changed: string;
  changedBy?: ChecklistItemPerson;
  /** Show the fields at once, from the row's Edit button. */
  startEditing?: boolean;
  onClose: () => void;
  onSave: (saved: { name: string; kind: string; text: string }) => void;
  onSend: () => void;
};

/** A note lifted into its sheet: read, or turned into its fields. */
export function NoteSheet({ open, onClose, ...note }: NoteSheetProps) {
  return (
    <SheetLayer open={open} onDismiss={onClose}>
      <NoteSheetContent {...note} onClose={onClose} />
    </SheetLayer>
  );
}

// Mounted while the layer is shown, so each opening starts fresh.
function NoteSheetContent({
  list,
  text,
  changed,
  changedBy,
  startEditing,
  onClose,
  onSave,
  onSend,
}: Omit<NoteSheetProps, "open">) {
  const fields = () => ({
    name: list.list_name,
    kind: list.list_kind as string,
    text,
  });
  const [draft, setDraft] = useState(startEditing ? fields : undefined);
  const title = (
    <>
      <Icon icon={PencilSimple} />
      <span className="min-w-[0] flex-1 overflow-hidden text-ellipsis whitespace-nowrap">
        {list.list_name}
      </span>
    </>
  );

  if (draft) {
    return (
      <Sheet
        title={title}
        onClose={onClose}
        actions={
          <>
            <Button
              kind="primary"
              disabled={!draft.name.trim()}
              onClick={() => {
                onSave(draft);
                setDraft(undefined);
              }}
            >
              <Icon icon={Check} />
              Save
            </Button>
            <Button kind="quiet" onClick={() => setDraft(undefined)}>
              Cancel
            </Button>
          </>
        }
      >
        <Field
          label="Title"
          value={draft.name}
          onValueChange={(name) => setDraft({ ...draft, name })}
        />
        <div className="flex flex-col gap-1">
          <span className="type-label text-text-2">Kind</span>
          <Segmented
            block
            aria-label="Kind"
            options={[
              { value: "note", label: "Note" },
              { value: "checklist", label: "Checklist" },
            ]}
            value={draft.kind}
            onValueChange={(kind) => setDraft({ ...draft, kind })}
          />
        </div>
        <Field
          multiline
          label="Text"
          value={draft.text}
          onValueChange={(words) => setDraft({ ...draft, text: words })}
        />
      </Sheet>
    );
  }
  return (
    <Sheet
      title={title}
      onClose={onClose}
      actions={
        <>
          <Button kind="primary" onClick={() => setDraft(fields())}>
            <Icon icon={PencilSimple} />
            Edit
          </Button>
          <Button kind="quiet" onClick={onSend}>
            <Icon icon={Devices} />
            Send to a device
          </Button>
        </>
      }
    >
      <NoteView
        inSheet
        title={list.list_name}
        text={text}
        changed={changed}
        changedBy={changedBy}
      />
    </Sheet>
  );
}
