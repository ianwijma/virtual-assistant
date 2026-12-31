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
  Something about the person themselves, such as what they do not eat,
  goes to their page "About you" instead, which every assistant knows. See
  [memory](../harness/memory.md#the-first-version-about-you). A recipe goes
  to the [kitchen](../modules/kitchen.md#recipes) once that is built.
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
  item can in the [clipboard](clipboard.md). The other device shows a
  short notice with the list's name and who sent it, and opening the
  notice opens the list. It offers the person's own devices and the
  household's; a private list goes only to the person's own. It is dimmed
  while home cannot be reached.
- A list is a household thing by default and is shared with everyone. A
  person can make one of their lists private. See
  [identity and sharing](identity-and-sharing.md).
- **Making a list private moves it,** with its items, from the household
  to that person, so it goes from everyone else's devices. It keeps its
  id. "Share with the household", in the share sheet of a private list,
  does the reverse.
- **Only the person who made a household list can make it private.** For
  anyone else, and for the first "Shopping" list, the entry is not in the
  menu.
- **A private list is shared with chosen persons** with the message
  `lists.share`, which names the list, the person and whether they may
  change it. `lists.end_share` ends it. Both are answered by `done` or
  `permission.denied`, and need a connection to home. The person gets a
  notification when a share starts, on their own devices only: no routing
  rule passes it on to another person or a household device. It is taken
  back when the share ends before they saw it. Who may do what is in
  [identity and sharing](identity-and-sharing.md#ownership-and-sharing).
- **The assistant shares a list by the names of the list and the person.**
  A name that two people have finds neither: it shares nothing and sends
  the person to the menu of the list. It ends a share without asking.
- **A change the assistant makes through its tool is a fresh change,**
  accepted now on the server's current state. It needs no "version I
  saw"; only a device's change must carry it.
- **A speaker the assistant does not recognise** who asks for a private
  list gets a household list instead, which everyone sees. The assistant
  says so. The request is not refused.
- **A tool does not guess between lists that share a name,** such as a
  private "Shopping" next to the household "Shopping" that the speaker
  can both see. The assistant asks which one is meant.
- **The assistant can remove an item and rename a list.** A guest may
  remove an item from a household list, but only a recognised person may
  rename a list. Another person's private list stays closed.
- **The assistant removes only the item that was named.** When no item
  has exactly that text but a similar one exists, such as "oat milk" for
  "milk", it asks first and removes nothing until the person says yes.
  Upper and lower case and spaces around the text make no difference. When
  two items fit, it asks which one.
- **A removal by the assistant is undone with "put it back",** in the
  same conversation. It removes at once and says what it removed. The
  item comes back at the end of the list, with its tick. It shows the
  person who asked to put it back as the one who added it, not the person
  who added it first (decision 2265).
- **The assistant does not rename a list to a name that another list the
  person can see already has.** It says so and asks for another name.
- **An admin's read of the household's lists** is the message
  `lists.household_read`, answered with `lists.household`. The reply
  holds names and counts only (decision 1673). When it counts another
  person's private lists, the read writes one access-log entry for that
  person (decision 1376). See
  [the admin panel](../clients/web-admin.md).
- **The names of the household's own lists** are the message
  `lists.household_names_read`, answered with `lists.household_names`: an
  id and a name each. It is for a choice in the admin panel, such as the
  pinned areas. It reads no private list, so it writes no access entry.
- **On a feature page an admin sees names and counts only:** for each
  person how many lists and entries they have, without a title, and for
  each household list its name and the number of entries, never an
  entry. The same rule holds for timers, email and the clipboard.
- **The A2UI renderer and bundled layouts package** copies synced list
  changes into the device's list tables, and adds a device-copy read for
  lists. That code sits in the client's sync path, outside the lists
  folders and outside the package's own folders.

## Open questions

None at the moment.
