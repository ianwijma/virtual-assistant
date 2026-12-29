import {
  Button,
  Field,
  Segmented,
  Setting,
  Sheet,
  SheetLayer,
  Toggle,
} from "@heem/ui";
import { useEffect, useRef, useState } from "react";
import { useFormSave } from "../saving/useFormSave";

export type NewListSheetProps = {
  open: boolean;
  onClose: () => void;
  /** Create was pressed with a name. True once it is saved: then the sheet closes. */
  onCreate: (
    listName: string,
    listKind: string,
    isPrivate: boolean,
  ) => Promise<boolean>;
};

/** The "New list" form sheet: a name, checklist or note, private or not, and Create. */
export function NewListSheet({ open, onClose, onCreate }: NewListSheetProps) {
  const [name, setName] = useState("");
  const [kind, setKind] = useState("checklist");
  const [isPrivate, setIsPrivate] = useState(false);
  const fields = useRef<HTMLDivElement>(null);
  // What was dropped the last time is not there the next. The keyboard starts on
  // the name, not on the X that is the first button. Not by touch: there it
  // would bring up the keyboard on the screen.
  useEffect(() => {
    if (!open) return;
    if (window.matchMedia("(hover: hover) and (pointer: fine)").matches)
      fields.current?.querySelector("input")?.focus({ preventScroll: true });
    setName("");
    setKind("checklist");
    setIsPrivate(false);
  }, [open]);
  const saving = useFormSave({
    open,
    onClose,
    makesNew: true,
    before: { Name: "", Kind: "checklist", Private: false },
    form: { Name: name, Kind: kind, Private: isPrivate },
  });
  const create = () => {
    const listName = name.trim();
    if (listName) saving.run(() => onCreate(listName, kind, isPrivate));
  };
  return (
    <SheetLayer open={open} onDismiss={onClose}>
      <Sheet
        kind="form"
        title="New list"
        onClose={onClose}
        unsaved={saving.unsaved}
        save={saving.state}
        actions={
          <Button
            kind="primary"
            disabled={!name.trim()}
            waiting={saving.waiting}
            onClick={create}
          >
            Create
          </Button>
        }
      >
        <div ref={fields} className="flex flex-col gap-4">
          <Field
            label="Name"
            placeholder="Weekend trip"
            value={name}
            onValueChange={setName}
            onKeyDown={(event) => {
              if (event.key === "Enter") create();
            }}
          />
          <Segmented
            block
            aria-label="Kind of list"
            value={kind}
            onValueChange={setKind}
            options={[
              { value: "checklist", label: "Checklist" },
              { value: "note", label: "Note" },
            ]}
          />
          <Setting
            className="px-[0]!"
            title="Private"
            description="Only you see it"
          >
            <Toggle
              aria-label="Private"
              checked={isPrivate}
              onCheckedChange={setIsPrivate}
            />
          </Setting>
          {saving.notice}
        </div>
      </Sheet>
    </SheetLayer>
  );
}
