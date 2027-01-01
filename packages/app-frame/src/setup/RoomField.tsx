import { Field } from "@heem/ui";
import { type KeyboardEvent, useId, useState } from "react";
import { canonicalRoom, matchRooms } from "./rooms";

/**
 * A text field with the existing rooms as suggestions. A room that is not in
 * the list can be typed: it is a new room. Arrow keys move, Enter takes the
 * lit suggestion, Escape closes the list.
 */
export function RoomField(props: {
  rooms: string[];
  value: string;
  onValueChange: (room: string) => void;
  /** Start with the list open (walk mode). */
  openAtStart?: boolean;
  /** It can be read, not changed: the device is being registered. */
  readOnly?: boolean;
}) {
  const { rooms, value, onValueChange, readOnly = false } = props;
  const listId = useId();
  const [open, setOpen] = useState(props.openAtStart ?? false);
  const [lit, setLit] = useState(-1);
  const suggestions = matchRooms(rooms, value);
  const showing = open && !readOnly && suggestions.length > 0;

  const take = (room: string) => {
    onValueChange(room);
    setOpen(false);
    setLit(-1);
  };

  const onKeyDown = (
    event: KeyboardEvent<HTMLInputElement | HTMLTextAreaElement>,
  ) => {
    if (readOnly) return;
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      if (!showing) {
        setOpen(true);
        return;
      }
      setLit(
        event.key === "ArrowDown"
          ? Math.min(lit + 1, suggestions.length - 1)
          : Math.max(lit - 1, 0),
      );
    } else if (
      event.key === "Enter" &&
      !event.nativeEvent.isComposing &&
      showing &&
      suggestions[lit]
    ) {
      event.preventDefault();
      take(suggestions[lit]);
    } else if (event.key === "Escape" && showing) {
      event.preventDefault();
      event.stopPropagation();
      setOpen(false);
      setLit(-1);
    }
  };

  return (
    <div className="relative">
      <Field
        label="Room"
        value={value}
        autoComplete="off"
        role="combobox"
        aria-expanded={showing}
        aria-controls={listId}
        aria-autocomplete="list"
        aria-activedescendant={lit >= 0 ? `${listId}-${lit}` : undefined}
        readOnly={readOnly}
        onValueChange={(room) => {
          onValueChange(room);
          setOpen(true);
          setLit(-1);
        }}
        onFocus={() => {
          if (!readOnly) setOpen(true);
        }}
        onBlur={() => {
          const exact = canonicalRoom(rooms, value);
          if (exact !== value && !readOnly) onValueChange(exact);
          setOpen(false);
          setLit(-1);
        }}
        onKeyDown={onKeyDown}
      />
      {showing && (
        <div
          id={listId}
          role="listbox"
          aria-label="Rooms"
          onMouseLeave={() => setLit(-1)}
          className="absolute top-full w-full z-10 mt-1 flex flex-col rounded-md border border-solid border-glass-edge bg-glass-solid p-1 shadow-[var(--shadow-3)]"
        >
          {suggestions.map((room, place) => (
            <div
              id={`${listId}-${place}`}
              key={room}
              role="option"
              tabIndex={-1}
              aria-selected={place === lit}
              // The field keeps the focus: take the room before it blurs.
              onMouseDown={(event) => {
                event.preventDefault();
                take(room);
              }}
              onMouseMove={() => setLit(place)}
              className={`type-body cursor-pointer rounded-sm px-3 py-2 text-text ${
                place === lit ? "bg-accent-soft" : ""
              }`}
            >
              {room}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
