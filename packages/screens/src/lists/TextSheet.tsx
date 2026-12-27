import type { HouseholdList } from "@heem/bridge";
import { Button, Field, Sheet, SheetLayer } from "@heem/ui";
import { useEffect, useRef, useState } from "react";
import { useFormSave } from "../saving/useFormSave";

/**
 * Why a line of this list, as it was seen last, cannot be changed any more. `held` is
 * the list as the core has it now.
 */
export function lineGone(
  held: HouseholdList | undefined,
  last: HouseholdList | undefined,
): string | undefined {
  if (held) {
    return held.may_change ? undefined : "You can only look at this list now.";
  }
  return last?.shared_by_owner
    ? "This list is not shared with you any more."
    : "This list was deleted.";
}

export type TextSheetProps = {
  open: boolean;
  /** The sheet's title, such as "Rename list". */
  title: string;
  /** The field's label, such as "Name". */
  fieldLabel: string;
  /** The words the field starts with. */
  initial: string;
  onClose: () => void;
  /** Save was pressed with words. True once they are saved: then the sheet closes. */
  onSave: (text: string) => Promise<boolean>;
  /**
   * Why the words have no place to go any more, such as that the list was deleted
   * meanwhile. They stay, and Save is off.
   */
  gone?: string;
  /** Whether it holds words that are not saved. */
  onUnsavedChange?: (unsaved: boolean) => void;
};

/** A small form sheet with one field: renames a list, or changes the words of an item. */
export function TextSheet({
  open,
  title,
  fieldLabel,
  initial,
  onClose,
  onSave,
  gone,
  onUnsavedChange,
}: TextSheetProps) {
  const [text, setText] = useState(initial);
  const [before, setBefore] = useState(initial);
  // The form takes its start when it opens, not when the copy changes under it.
  const initialRef = useRef(initial);
  initialRef.current = initial;
  useEffect(() => {
    if (!open) return;
    setText(initialRef.current);
    setBefore(initialRef.current);
  }, [open]);
  const saving = useFormSave({
    open,
    onClose,
    before: { [fieldLabel]: before },
    form: { [fieldLabel]: text },
  });
  const isUnsaved = open && saving.unsaved.length > 0;
  useEffect(() => onUnsavedChange?.(isUnsaved), [isUnsaved, onUnsavedChange]);
  const save = () => {
    const words = text.trim();
    if (words && !gone) saving.run(() => onSave(words));
  };
  return (
    <SheetLayer open={open} onDismiss={onClose}>
      <Sheet
        kind="form"
        title={title}
        onClose={onClose}
        unsaved={saving.unsaved}
        save={saving.state}
        actions={
          <Button
            kind="primary"
            disabled={gone !== undefined || !text.trim()}
            waiting={saving.waiting}
            onClick={save}
          >
            Save
          </Button>
        }
      >
        <Field
          label={fieldLabel}
          autoFocus
          value={text}
          message={gone}
          onValueChange={setText}
          onKeyDown={(event) => {
            if (event.key === "Enter") save();
          }}
        />
        {gone ? null : saving.notice}
      </Sheet>
    </SheetLayer>
  );
}
