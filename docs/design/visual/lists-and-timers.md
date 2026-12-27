# Lists and timers screens

How the lists area and the timers area look. Part of
[the visual design](README.md). What they do is in
[lists](../technical/server/lists.md) and
[timers](../technical/server/timers.md). Both are described screens,
bundled in the client build; see [A2UI](../technical/a2ui.md).

Status: every screen of both areas is approved by the owner, on the
phone, at tablet width and in the desktop launcher. They are drawn on [the lists page](components/screens/lists.html) and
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
- **The entries are in the sections "Household" and "Private",** with
  "Shared with you" between them for who is given a list. A
  Household row shows every household person as avatars at its end, as a
  household list belongs to everyone in the household.
- **"New list" is a quiet full-width row at the foot of the entries.**
- **A touch on a row opens the entry as a screen of its own.** The top
  bar has the back link "Lists", the title, and a menu button with
  three dots at its end.
- **The menu of an open entry holds Rename, Turn into a note, Pin list
  and Make private.** On a note it says "Turn into a checklist". This is
  how an entry is switched between the two kinds; the owner chose "B. In
  the top bar's menu" from three designs.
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
  list sheet and in the menu of the open entry. The ticks are kept. A
  checklist turned into a note shows its lines as plain text, in the same
  order. See [lists](../technical/server/lists.md).
- **The menu of a held row holds Rename, Pin list, Send to a device and
  Make private, and Delete last,** in the danger colour. "Pin list" puts
  the list on the tab bar as one of the person's four.
- **A private list is shared in a sheet with a switch per person.**
  "Share" in the menu of the list opens it. It holds everyone else of the household, and
  "Share with the household" last. A switch works at once. The same sheet
  shows who has the list and takes somebody off. The owner chose "B. A
  switch per person" from three designs.
- **What a person may do stands on the second line under their name,**
  "Can change" or "Can look" in the accent, with a caret. A touch on it
  opens a small menu with the two. The owner chose "B. On the second line"
  from three designs.
- **A shared private list shows the people who have it at its end,** in
  place of the lock. It stays in the section "Private" of its owner.
- **What others share with a person is in a section "Shared with you",**
  between Household and Private. Its second line starts with the owner's
  name, and the owner's avatar is at its end.
- **An open list that somebody else shared says so above its items:**
  "Shared by Alex", and "You can look" when that is all. Its menu holds
  Pin list and "Remove from my lists", in the danger colour.
- **A share that starts sends a notification,** "Alex shared a list with
  you" with the name of the list. When it ends, a banner in the lists area
  says "Alex stopped sharing" with the name, until the person leaves the
  area. A notification that is taken back goes from the phone, the card
  and Overview without a word.
- **While home cannot be reached the share sheet says so in a banner,**
  and its switches are off for a touch.
- **A switch in the share sheet shows a choice only while it is asked of
  home.** After the answer, 4 seconds without one, or a lost connection it
  shows who has the list, and the sheet says "That was not saved. Try
  again." when the choice did not come true.
- **Words typed in what somebody else shares stay when the share ends or
  becomes "Can look".** The sheet says why, its Save is off, and the words
  can still be copied. They do not become a new note.
- **A menu that is open closes when its list goes,** or when what the
  person may do with it changes.
- **A shared list that goes to the household stays open** for the person
  it was shared with, and no banner tells of an end.
- **An empty lists area says "No lists yet."** with the "New list" row
  under it.
- **While home cannot be reached an open list shows the banner,** a
  changed item carries "Waiting to send", and the chip that counts the
  waiting changes, a crossed cloud and the number, takes the place of
  the menu button in the top bar. The menu button moves into the page,
  at the right above the items, as [components](components.md) says for
  the top bar.
- **A touch on an item's text turns it into a field in place,** as "Add
  an item" does. The round tick alone ticks it. Holding an item opens
  its menu, with Edit and Delete.
- **At tablet width the lists area is three columns:** the side bar with
  Lists chosen, a list column with the entries in their two sections and
  "New list" at its foot, and the open entry beside it, with its title,
  what is left, the menu button at the end of the title line, and the
  items.
- **In the desktop launcher the entries are compact rows at the left,**
  with what is left on the same line, and the highlighted entry is
  previewed at the right. The foot shows Enter Open, Ctrl N New and
  Ctrl K Actions.
- **An open list in the launcher shows its items as compact rows.**
  Enter ticks the highlighted item, as Ctrl D does, and Ctrl E edits its
  text. The highlighted row shows the Enter key. The last row "Add an
  item" takes Ctrl N, and Esc goes back.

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
- **"New alarm" is a form sheet:** a field Time, a select Day, seven day
  chips under "Repeats on", an optional Name, a select "Rings on", and
  Save.
- **"New reminder" is a form sheet:** the field "Remind me to", a select
  Day, a field Time, a select Repeats, and Save.
- **Day is a list:** Today, Tomorrow, the five days after them by name and
  date, and "Another date", which opens a date field under it. It starts
  at today, or at tomorrow once the time has passed today. A time that has
  passed on the chosen day says so under Time, and Save is off. Changing
  an alarm or a reminder shows its day too. For one that repeats, the
  select says "Starts on" (decision 2256).
- **An alarm that rings once says its day in its second line,** such as
  "07:00 · Friday 15 January", or "Tomorrow". More than 300 days ahead the
  year is with it. One that repeats says its days, and "from" with the
  first day while that is still ahead. One that has rung shows as off.
- **An empty timers area says "No timers yet."** The New button stays.
- **While home cannot be reached the area shows the banner.** A timer
  keeps running, a changed one carries "Waiting to send" as its second
  line, and the top bar shows the chip that counts the waiting changes.
- **"Rings on" offers this device and the other devices.** "Everywhere"
  is not a choice of its own. See
  [timers](../technical/server/timers.md).
- **At tablet width the timers area is a page beside the side bar:** the
  title, one sentence, the primary "New" button at the top right, and the
  three sections as plain cards in one column of at most 640.
- **In the desktop launcher the timers area is compact rows in the
  groups Timers, Alarms and Reminders.** A running timer shows the time
  that is left and where it rings, on one line. An alarm or a reminder more
  than a day ahead shows its day and time instead. The highlighted row shows the
  Enter key, and an alarm that is off is dimmed with "Off". The foot
  shows Enter Open, Ctrl P Pause and Ctrl N New; Ctrl K Actions drops
  from its end where the window is too narrow.
- **A new timer in the launcher is the same form in place of the list,**
  with Enter Start and Esc Back in the foot.

## Open questions

None at the moment.
