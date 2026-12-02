# Lists and timers screens

How the lists area and the timers area look. Part of
[the visual design](README.md). What they do is in
[lists](../technical/server/lists.md) and
[timers](../technical/server/timers.md). Both are described screens,
bundled in the client build; see [A2UI](../technical/a2ui.md).

Status: the phone screens of both areas are approved by the owner. They
are drawn on [the lists page](components/screens/lists.html) and
[the timers page](components/screens/timers.html) of
[the component library](components/README.md), level 3. What is drawn on
an approved screen counts as approved with it.

## Design

### The lists area

- **The lists area is one quiet row per entry.** A row has the icon of
  its kind, a checklist or a note, then the title, and a second line:
  what is left, such as "3 left of 8", or the first words of a note. At
  its end are the people it is shared with, or a lock on a private one.
  This is "A. Rows" on
  [the lists area board](examples/lists-area-board.html).
- **The entries are in two sections, "Household" and "Private".**
- **"New list" is a quiet full-width row at the foot of the entries.**
- **A touch on a row opens the entry as a screen of its own.** The top
  bar has the back link "Lists", the title, and a pen at its end to
  rename it.
- **An open checklist shows the open items first and the ticked ones
  after them, struck through.** Each item has the avatar of the person
  who added it at its end. The last row is "Add an item".
- **"Add an item" turns into a text field in place,** at the foot of the
  list.
- **An open note is its text on a plain surface,** with one quiet line
  under it: who saved it and when. The note card is designed in its own
  thread.
- **"New list" opens a form sheet:** a field "Name", the choice
  Checklist or Note, a toggle "Private" with the line "Only you see it",
  and Create as the one primary button.
- **A checklist and a note can be switched into each other,** in the New
  list sheet and in the open entry. The ticks are kept. See
  [lists](../technical/server/lists.md).
- **The menu of a held row holds Rename, Pin list, Send to a device and
  Make private, and Delete last,** in the danger colour. "Pin list" puts
  the list on the tab bar as one of the person's four.
- **An empty lists area says "No lists yet."** with the "New list" row
  under it.
- **While home cannot be reached an open list shows the banner,** a
  changed item carries "Waiting to send", and the chip that counts the
  waiting changes takes the place of the pen in the top bar.

### The timers area

- **The timers area is one stream with three section labels: Timers,
  Alarms and Reminders.** Every item is a card in its row form. A timer
  has its one small button, an alarm has a toggle at its end, and a
  reminder has its time at its end. This is "A. Sections" on
  [the timers area board](examples/timers-area-board.html).
- **The second line of a timer says when it ends and where it rings,**
  such as "18:40 · Kitchen tablet". A paused one says "Paused" and where.
- **One "New" button, in the accent, floats above the tab bar.** A touch
  opens a small menu right above it: Timer, Alarm and Reminder.
- **A ringing timer is first in the area.** Its second line says
  "Ringing" and where, and Stop is the one primary button. The New
  button is quiet while something rings.
- **A touch on a timer lifts it into its sheet:** the name, where it
  rings, the large number, when it ends, and its three buttons.
- **"New timer" is a form sheet:** the fields Minutes and Seconds, an
  optional Name, a select "Rings on" that starts at this device, and
  Start as the primary button.
- **"New alarm" is a form sheet:** a field Time, seven day chips under
  "Repeats on", an optional Name, a select "Rings on", and Save.
- **"New reminder" is a form sheet:** the field "Remind me to", a select
  Day, a field Time, a select Repeats, and Save.
- **An empty timers area says "No timers yet."** The New button stays.
- **While home cannot be reached the area shows the banner.** A timer
  keeps running, a changed one carries "Waiting to send" as its second
  line, and the top bar shows the chip that counts the waiting changes.

## Open questions

- Reading: a checklist and a note are one kind of entry. In a checklist
  every line is an item that can be ticked. An entry can be switched
  between the two at any time, in the New list sheet and in the open
  entry, and the ticks are kept when it is switched to a note and back.
- Reading: "we should just pin, call it pin list" means that the action
  that puts a list on the tab bar is worded "Pin list", in place of "Put
  on the bar".
