import {
  Button,
  Field,
  Segmented,
  Setting,
  Sheet,
  SheetLayer,
  Toggle,
} from "@heem/ui";
import { useState } from "react";

export type NewListSheetProps = {
  open: boolean;
  onClose: () => void;
  /** Create was pressed with a name. */
  onCreate: (listName: string, listKind: string, isPrivate: boolean) => void;
};

/** The "New list" form sheet: a name, checklist or note, private or not, and Create. */
export function NewListSheet({ open, onClose, onCreate }: NewListSheetProps) {
  const [name, setName] = useState("");
  const [kind, setKind] = useState("checklist");
  const [isPrivate, setIsPrivate] = useState(false);
  const create = () => {
    const listName = name.trim();
    if (!listName) return;
    onCreate(listName, kind, isPrivate);
    setName("");
    setKind("checklist");
    setIsPrivate(false);
  };
  return (
    <SheetLayer open={open} onDismiss={onClose}>
      <Sheet
        kind="form"
        title="New list"
        onClose={onClose}
        actions={
          <Button kind="primary" disabled={!name.trim()} onClick={create}>
            Create
          </Button>
        }
      >
        <div className="flex flex-col gap-4">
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
        </div>
      </Sheet>
    </SheetLayer>
  );
}
