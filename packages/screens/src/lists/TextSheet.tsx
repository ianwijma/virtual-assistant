import { Button, changedNames, Field, Sheet, SheetLayer } from "@heem/ui";
import { useEffect, useRef, useState } from "react";
import { useFormSave } from "../saving/useFormSave";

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
  /** The list was deleted meanwhile: the words stay, but have no place to go. */
  gone?: boolean;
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
  const unsaved = changedNames(
    { [fieldLabel]: before },
    { [fieldLabel]: text },
  );
  const isUnsaved = open && unsaved.length > 0;
  useEffect(() => onUnsavedChange?.(isUnsaved), [isUnsaved, onUnsavedChange]);
  const saving = useFormSave({ open, onClose, form: text });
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
        unsaved={unsaved}
        save={saving.state}
        actions={
          <Button
            kind="primary"
            disabled={gone || !text.trim()}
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
          message={gone ? "This list was deleted." : undefined}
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
