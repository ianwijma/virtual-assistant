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
- "Remember this for me" is handled here. Each remembered thing becomes
  its own private note list, owned by the person speaking, or by the
  household when the person is not known, with one item for each line.
  It is how an assistant keeps
  something across conversations, because it has no memory of its own
  for now. See [assistants](../voice/assistants.md).
- **One list is one entry:** a checklist or a note, with its lines as
  items. The server keeps them in the tables `lists` and `list_items`.
- **A household checklist "Shopping" exists from the first set-up.** The
  server creates it then, written as a normal list event so that every
  device sees it.
- **Each device keeps lists in tables of its own** in the device store,
  not only in the saved sync events. See
  [data and sync](data-and-sync.md#the-database).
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
- **A change the assistant makes through its tool is a fresh change,**
  accepted now on the server's current state. It needs no "version I
  saw"; only a device's change must carry it.
- **A speaker the assistant does not recognise** who asks for a private
  list gets a household list instead, which everyone sees. The assistant
  says so. The request is not refused.
- **A tool does not guess between lists that share a name,** such as a
  private "Shopping" next to the household "Shopping" that the speaker
  can both see. The assistant asks which one is meant.
- **An admin's read of the household's lists** is the message
  `lists.household_read`, answered with `lists.household`. When the
  reply holds another person's private list, the read writes one
  access-log entry for that person (decision 1376). See
  [the admin panel](../clients/web-admin.md).
- **The thread that builds the lists screen in the client** copies
  synced list changes into the device's list tables, as its first step.
  That code sits in the client's sync path, outside the lists folders.

## Open questions

- What does the read-only view of people's content on a feature page
  leave out? The owner's example: a birthday gift list that the admin
  should not see. See
  [web-admin](../clients/web-admin.md#open-questions).
- The Lists admin page is not designed. A page built on a reading stays
  in pull request #168 as a placeholder: household lists only (private
  lists are not shown); an admin renames a list and removes an entry.
  Feedback (owner, 2026-12-09): design it before implementing, using
  existing components and existing views as examples. The page is
  reworked after the design is approved. This is design work for a design
  thread the owner starts.
- The real server has only the admin reads timers.household_read and
  lists.household_read; no admin message changes a timer, an alarm or a
  list. The Done when of Admin pages: features asks the timers and lists
  pages to save a change with the save bar. Which package adds the admin
  writes, and does Admin pages: features wait for them?
  Suggested answer: The timers and lists pages finish read-only in Admin
  pages: features (in line with the reading that people's content is
  shown read-only on a feature page); their admin writes, if any, come
  with the design of those pages (the open questions on the Timers and
  Lists admin pages). The Done when's "save a change" holds for the
  routing and feedback pages.
