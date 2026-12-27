import { Button, Keys } from "@heem/ui";
import { type KeyboardEvent, useEffect, useRef, useState } from "react";
import { chordShown, heldKeys, keyTextOf } from "./listening";

/**
 * The field that waits for keys: it shows the keys held, and when all are
 * released a chord with a modifier and one other key, or F1 to F24 alone, is
 * handed on. Any other chord is ignored and the field keeps waiting.
 */
export function KeyCapture({
  onChosen,
  onCancel,
}: {
  onChosen: (keyText: string) => void;
  onCancel: () => void;
}) {
  const field = useRef<HTMLDivElement>(null);
  const down = useRef(new Set<string>());
  const chord = useRef<string | null>(null);
  const [held, setHeld] = useState<string[]>([]);

  useEffect(() => field.current?.focus(), []);

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    event.preventDefault();
    event.stopPropagation();
    if (event.key === "Escape") return onCancel();
    down.current.add(event.code);
    const { modifiers, key } = heldKeys(event);
    const text = keyTextOf(event);
    if (text) chord.current = text;
    setHeld(chordShown([...modifiers, ...(key ? [key] : [])].join("+")));
  };

  const onKeyUp = (event: KeyboardEvent<HTMLDivElement>) => {
    event.preventDefault();
    down.current.delete(event.code);
    if (down.current.size > 0) return;
    const text = chord.current;
    chord.current = null;
    setHeld([]);
    if (text) onChosen(text);
  };

  // Another window has the keyboard: the releases go there. Without this a
  // modifier would count as held for good, and no chord would ever be done.
  const onBlur = () => {
    down.current.clear();
    chord.current = null;
    setHeld([]);
  };

  return (
    <div className="flex items-center gap-2">
      {/* biome-ignore lint/a11y/useSemanticElements: it shows keys, which an input cannot */}
      <div
        ref={field}
        tabIndex={0}
        role="textbox"
        aria-label="New key"
        onKeyDown={onKeyDown}
        onKeyUp={onKeyUp}
        onBlur={onBlur}
        className="flex h-control-sm min-w-[0] flex-1 items-center rounded-sm border border-line border-solid bg-control px-2 type-body text-text outline-solid outline-accent outline-focus outline-offset-focus"
      >
        {held.length > 0 ? <Keys keys={held} /> : null}
      </div>
      <Button size="small" onClick={onCancel}>
        Cancel
      </Button>
    </div>
  );
}
