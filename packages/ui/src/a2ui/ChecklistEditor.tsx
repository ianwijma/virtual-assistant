import { Plus } from "@heem/assets/icons";
import { type KeyboardEvent, useId, useLayoutEffect, useRef } from "react";
import { Checkbox } from "../core/checkbox/Checkbox";
import { Icon } from "../core/icon/Icon";
import { cx } from "../core/shared/hooks";

export type ChecklistEditorItem = {
  /** Stays the same while the item is edited. */
  key: string;
  text: string;
  ticked: boolean;
};

export type ChecklistEditorProps = {
  label: string;
  /** In their own order: a tick does not move an item while it is edited. */
  items: readonly ChecklistEditorItem[];
  onTextChange: (key: string, text: string) => void;
  onToggle: (key: string) => void;
  onRemove: (key: string) => void;
  /** The words in the row "Add an item". */
  adding: string;
  onAddingChange: (text: string) => void;
  /** New items for the end of the list, one for each text. */
  onAdd: (texts: string[]) => void;
  readOnly?: boolean;
};

const lineOf = "flex min-h-control-sm items-start";
// A line grows with its words, so that a long item can be read whole.
const wordsOf =
  "type-body field-sizing-content min-h-[1lh] min-w-[0] flex-1 resize-none overflow-hidden bg-transparent py-[calc((var(--control-h-sm)-1lh)/2)] caret-accent outline-none placeholder:text-text-2";

function linesOf(text: string): string[] {
  return text
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter(Boolean);
}

/**
 * The items of a checklist in one field, as a note's edit sheet shows them:
 * each with its tick and its words, and "Add an item" as the last row. Enter
 * goes on to the next row. Pasted lines become an item each.
 */
export function ChecklistEditor({
  label,
  items,
  onTextChange,
  onToggle,
  onRemove,
  adding,
  onAddingChange,
  onAdd,
  readOnly,
}: ChecklistEditorProps) {
  const labelId = useId();
  const box = useRef<HTMLDivElement>(null);
  const rows = () => box.current?.querySelectorAll("textarea") ?? [];
  const focusRow = (index: number) => rows()[index]?.focus();
  // The last press of Backspace took an item away.
  const removed = useRef(false);

  // A new item pushes the row that is typed in down: keep it in sight.
  const count = items.length;
  const countBefore = useRef(count);
  useLayoutEffect(() => {
    const grew = count > countBefore.current;
    countBefore.current = count;
    const last = box.current?.querySelector("textarea[data-adds]");
    if (grew && last === document.activeElement) {
      last?.scrollIntoView?.({ block: "nearest" });
    }
  }, [count]);

  const change = (item: ChecklistEditorItem, index: number, text: string) => {
    if (!/[\r\n]/.test(text)) {
      onTextChange(item.key, text);
      return;
    }
    // Some phone keyboards tell of Enter only by the line break it leaves, and
    // some correct the word in the same event. Any other text was pasted.
    const [first = "", ...others] =
      text.replace(/\r?\n/, "") === item.text ? [item.text] : linesOf(text);
    if (first !== item.text) onTextChange(item.key, first);
    if (others.length > 0) onAdd(others);
    else focusRow(index + 1);
  };

  const changeAdding = (text: string) => {
    if (!/[\r\n]/.test(text)) {
      onAddingChange(text);
      return;
    }
    addLines(text);
  };

  /** What stands in the row "Add an item" becomes items. */
  const addLines = (text: string) => {
    const added = linesOf(text);
    if (added.length === 0) return;
    onAdd(added);
    onAddingChange("");
  };

  const composing = (event: KeyboardEvent) => event.nativeEvent.isComposing;

  return (
    // biome-ignore lint/a11y/useSemanticElements: the frame of a field, not a set of form fields
    <div
      role="group"
      aria-labelledby={labelId}
      className="flex w-full min-w-[0] flex-col gap-1"
    >
      <span id={labelId} className="type-label text-text-2">
        {label}
      </span>
      <div
        ref={box}
        className={cx(
          "flex w-full min-w-[0] flex-col rounded-md border border-line p-3",
          "outline-solid outline-transparent outline-focus outline-offset-focus focus-within:outline-accent",
          readOnly ? "border-dashed bg-transparent" : "border-solid bg-control",
        )}
      >
        {items.map((item, index) => (
          <div key={item.key} className={lineOf}>
            <Checkbox
              className="min-h-control-sm! flex-none"
              aria-label={`Done: ${item.text}`}
              checked={item.ticked}
              disabled={readOnly}
              onChange={() => onToggle(item.key)}
            />
            <textarea
              rows={1}
              aria-label={`Item ${index + 1}`}
              enterKeyHint="next"
              readOnly={readOnly}
              value={item.text}
              className={cx(
                wordsOf,
                item.ticked ? "text-text-3 line-through" : "text-text",
              )}
              onChange={(event) => change(item, index, event.target.value)}
              onKeyDown={(event) => {
                if (readOnly || composing(event)) return;
                if (event.key === "Enter") {
                  event.preventDefault();
                  focusRow(index + 1);
                }
                if (event.key !== "Backspace") return;
                // Held, the key empties its own item and stops there: neither
                // the item nor the words of the one above go with it.
                if (event.repeat) {
                  if (removed.current) event.preventDefault();
                  return;
                }
                removed.current = item.text === "";
                if (!removed.current) return;
                event.preventDefault();
                focusRow(index === 0 ? 1 : index - 1);
                onRemove(item.key);
              }}
            />
          </div>
        ))}
        <div className={lineOf}>
          {/* The gap that the tick of an item brings itself. */}
          <span className="mr-3 flex min-h-control-sm flex-none items-center text-text-2">
            <Icon icon={Plus} />
          </span>
          <textarea
            rows={1}
            data-adds=""
            aria-label="Add an item"
            placeholder="Add an item"
            enterKeyHint="enter"
            readOnly={readOnly}
            value={adding}
            className={cx(wordsOf, "text-text")}
            onChange={(event) => changeAdding(event.target.value)}
            onKeyDown={(event) => {
              if (readOnly || composing(event)) return;
              if (event.key === "Enter") {
                event.preventDefault();
                addLines(adding);
              }
              if (event.key !== "Backspace") return;
              // Still held after it took an item away: it stops here too.
              if (event.repeat && removed.current) event.preventDefault();
              if (!event.repeat) removed.current = false;
            }}
          />
        </div>
      </div>
    </div>
  );
}
