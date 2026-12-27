import { Check, Devices, PencilSimple } from "@heem/assets/icons";
import type { HouseholdList } from "@heem/bridge";
import {
  Button,
  ChecklistEditor,
  type ChecklistItemPerson,
  Field,
  Icon,
  NoteError,
  NoteView,
  Segmented,
  Sheet,
  SheetLayer,
} from "@heem/ui";
import { useEffect, useState } from "react";
import {
  type DraftItem,
  draftOf,
  inKind,
  type NoteDraft,
  settledItems,
  unsavedNames,
  withAdded,
} from "./noteDraft";
import type { NoteEdit, NoteSaved } from "./saveNote";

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
  /** `before` is the list as editing began. */
  onSave: (before: HouseholdList, edit: NoteEdit) => Promise<NoteSaved>;
  onSend: () => void;
  /**
   * The note went while its words were edited. Of the person's own note Save makes a
   * new one; somebody else's, which is not shared any more, is saved nowhere.
   */
  gone?: boolean;
  /** Whether it holds words that are not saved. */
  onUnsavedChange?: (unsaved: boolean) => void;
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
  gone,
  onUnsavedChange,
}: Omit<NoteSheetProps, "open">) {
  const [draft, setDraft] = useState(() =>
    startEditing ? draftOf(list) : undefined,
  );
  const unsaved = draft ? unsavedNames(draft) : [];
  const isUnsaved = unsaved.length > 0;
  useEffect(() => onUnsavedChange?.(isUnsaved), [isUnsaved, onUnsavedChange]);
  useEffect(() => () => onUnsavedChange?.(false), [onUnsavedChange]);
  const [saving, setSaving] = useState(false);
  const [failed, setFailed] = useState(false);
  const save = async (edited: NoteDraft) => {
    const { name, kind } = edited;
    const items = settledItems(edited);
    setSaving(true);
    setFailed(false);
    const result = await onSave(edited.before, { name, kind, items });
    setSaving(false);
    if (result.saved) setDraft(undefined);
    else {
      setDraft({
        ...edited,
        before: result.before,
        items: result.items,
        adding: "",
      });
      setFailed(true);
    }
  };
  const title = (
    <>
      <Icon icon={PencilSimple} />
      <span className="min-w-[0] flex-1 overflow-hidden text-ellipsis whitespace-nowrap">
        {list.list_name}
      </span>
    </>
  );

  // Somebody else's note that the person may not change any more: what they typed
  // stays to be read and copied, and is saved nowhere.
  let closed: string | undefined;
  if (list.shared_by_owner && gone) {
    closed = "This note is not shared with you any more.";
  } else if (!list.may_change) closed = "You can only look at this note now.";
  const fixed = saving || closed !== undefined;

  if (draft) {
    // Two changes can come in one event, such as pasted lines: each goes on
    // from the one before.
    const change = (next: (now: NoteDraft) => NoteDraft) =>
      setDraft((now) => now && next(now));
    const changeItem = (
      key: string,
      next: (item: DraftItem) => Partial<DraftItem>,
    ) =>
      change((now) => ({
        ...now,
        items: now.items.map((item) =>
          item.key === key ? { ...item, ...next(item) } : item,
        ),
      }));
    return (
      <Sheet
        title={title}
        onClose={onClose}
        unsaved={unsaved}
        save={saving ? "running" : failed ? "failed" : undefined}
        actions={
          <>
            <Button
              kind="primary"
              disabled={closed !== undefined || !draft.name.trim()}
              // Waiting, not off: it keeps the focus and takes no press.
              waiting={saving}
              onClick={() => void save(draft)}
            >
              <Icon icon={Check} />
              Save
            </Button>
            <Button
              kind="quiet"
              aria-disabled={saving || undefined}
              onClick={() => {
                if (saving) return;
                setFailed(false);
                setDraft(undefined);
              }}
            >
              Cancel
            </Button>
          </>
        }
      >
        {/* Somebody else's note keeps its title and its kind. */}
        {list.shared_by_owner ? null : (
          <>
            <Field
              label="Title"
              value={draft.name}
              readOnly={saving}
              onValueChange={(name) => change((now) => ({ ...now, name }))}
            />
            <div className="flex flex-col gap-1">
              <span className="type-label flex items-center gap-2 text-text-2">
                Kind
                {draft.kind === draft.before.list_kind ? null : (
                  <span className="size-2 shrink-0 rounded-full bg-accent">
                    <span className="sr-only">changed</span>
                  </span>
                )}
              </span>
              <Segmented
                block
                aria-label="Kind"
                options={[
                  { value: "note", label: "Note" },
                  { value: "checklist", label: "Checklist" },
                ]}
                value={draft.kind}
                aria-disabled={saving || undefined}
                onValueChange={(kind) => {
                  if (!saving) change((now) => inKind(now, kind));
                }}
              />
            </div>
          </>
        )}
        {draft.kind === "checklist" ? (
          <ChecklistEditor
            label="Items"
            items={draft.items}
            readOnly={fixed}
            onTextChange={(key, words) =>
              changeItem(key, () => ({ text: words }))
            }
            onToggle={(key) =>
              changeItem(key, (item) => ({ ticked: !item.ticked }))
            }
            onRemove={(key) =>
              change((now) => ({
                ...now,
                items: now.items.filter((item) => item.key !== key),
              }))
            }
            adding={draft.adding}
            onAddingChange={(adding) => change((now) => ({ ...now, adding }))}
            onAdd={(texts) => change((now) => withAdded(now, texts))}
          />
        ) : (
          <Field
            multiline
            label="Text"
            value={draft.text}
            readOnly={fixed}
            hint={
              draft.items.some((item) => item.ticked)
                ? "The ticks are kept if you turn it into a checklist again."
                : undefined
            }
            onValueChange={(words) =>
              change((now) => ({ ...now, text: words }))
            }
          />
        )}
        {closed || gone ? (
          <p role="status" className="type-label m-[0] text-text-2">
            {closed
              ? `${closed} You can still copy your words.`
              : "This note was deleted. Save makes a new note with your words."}
          </p>
        ) : null}
        {failed && !closed ? (
          <NoteError>
            Not everything was saved. What you typed is still here.
          </NoteError>
        ) : null}
      </Sheet>
    );
  }
  return (
    <Sheet
      title={title}
      onClose={onClose}
      unsaved={unsaved}
      actions={
        <>
          {list.may_change ? (
            <Button kind="primary" onClick={() => setDraft(draftOf(list))}>
              <Icon icon={PencilSimple} />
              Edit
            </Button>
          ) : null}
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
