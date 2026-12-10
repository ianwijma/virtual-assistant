# Lists

Lists kept by the system, such as a shopping list, and things a person
asks an assistant to remember. Part of [the server design](README.md).

Status: draft. Only the outline is decided.

## Design

- Lists are a system feature in the first release. Their data lives on
  the server.
- **An entry is like a note in Google Keep.** It is either a list of
  items that can be ticked off, or plain text.
- **A checklist and a note are one kind of entry.** In a checklist every
  line is an item that can be ticked. An entry can be switched between
  the two at any time. Each line of a note becomes one item. The ticks
  are kept when it is switched to a note and back, so a switch by
  mistake loses nothing: turning it into a checklist again shows the
  same ticks. The server stores that memory of the ticks with the entry.
  Where the switch is: for a checklist, in the menu of the open entry,
  see [lists and timers screens](../../visual/lists-and-timers.md); for
  a note, also the "Kind" of the note card's edit view, see
  [components](../../visual/components.md#note-card).
- Lists are shown and edited in every client, as a screen described with
  [A2UI](../a2ui.md).
- A lists [module](../modules/README.md) gives an assistant the tools to
  use them, such as adding an item or reading a list out.
- "Remember this for me" is handled here, and is saved as a plain text
  entry. It is how an assistant keeps
  something across conversations, because it has no memory of its own
  for now. See [assistants](../voice/assistants.md).
- **Each item records who added it and when,** so that a shared list
  can show the person's photo and accent beside it, see
  [colour](../../visual/colour.md).
- **A list item is created, edited and ticked off by hand** on any
  client as well as by an assistant. A single list, such as Shopping,
  can be pinned as one of a person's four areas, which are kept per
  device, see [settings](settings.md).
- **Two changes to the same entry or item** follow the rule in
  [data and sync](data-and-sync.md#two-changes-to-the-same-record): the
  first change stands. Adding an item is only added data and has no
  conflict.
- **A list can be sent to another of the person's devices,** as an
  item can in the [clipboard](clipboard.md).
- A list is a household thing by default and is shared with everyone. A
  person can make one of their lists private. See
  [identity and sharing](identity-and-sharing.md).

## Open questions

- Does a household "Shopping" checklist exist from the start, or does
  someone have to create it?
  Suggested answer: it exists from the start. The server creates one
  household checklist "Shopping" at first setup, written as a
  `list.created` event so devices see it. The conversation tests of the
  server already expect a list "list-shopping".
- Is a list one entry, like a Google Keep note (a checklist or plain
  text, with lines as items), or does a list hold several entries?
  Suggested answer: one list is one entry, which is how the lists
  interface already works, with the kind on the list. The tables are
  `lists` and `list_items`, not `list_entries`.
- On a device, are the saved sync events, which the device store already
  keeps, enough to hold the lists offline, or do lists need tables of
  their own in the device store?
  Suggested answer: the saved events are enough for now. The core's list
  view folds them into the lists. Tables of their own are only needed if
  folding gets slow. They would sit in the device store, which the
  Lists package does not own.
- Where does "remember this" go: one private note list for each
  remembered thing, or lines in a single "Remembered" list?
  Suggested answer: one private note list for each remembered thing,
  owned by the person speaking, or by the household when no person is
  known, with one item for each line.
