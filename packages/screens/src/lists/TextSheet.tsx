import { Button, Field, Sheet, SheetLayer } from "@heem/ui";
import { useEffect, useState } from "react";

export type TextSheetProps = {
  open: boolean;
  /** The sheet's title, such as "Rename list". */
  title: string;
  /** The field's label, such as "Name". */
  fieldLabel: string;
  /** The words the field starts with. */
  initial: string;
  onClose: () => void;
  /** Save was pressed with words that are not empty. */
  onSave: (text: string) => void;
};

/** A small form sheet with one field: renames a list, or changes the words of an item. */
export function TextSheet({
  open,
  title,
  fieldLabel,
  initial,
  onClose,
  onSave,
}: TextSheetProps) {
  const [text, setText] = useState(initial);
  useEffect(() => {
    if (open) setText(initial);
  }, [open, initial]);
  const save = () => {
    const words = text.trim();
    if (words) onSave(words);
  };
  return (
    <SheetLayer open={open} onDismiss={onClose}>
      <Sheet
        kind="form"
        title={title}
        onClose={onClose}
        actions={
          <Button kind="primary" disabled={!text.trim()} onClick={save}>
            Save
          </Button>
        }
      >
        <Field
          label={fieldLabel}
          autoFocus
          value={text}
          onValueChange={setText}
          onKeyDown={(event) => {
            if (event.key === "Enter") save();
          }}
        />
      </Sheet>
    </SheetLayer>
  );
}
