# Lists and timers screens

How the lists area and the timers area look. Part of
[the visual design](README.md). What they do is in
[lists](../technical/server/lists.md) and
[timers](../technical/server/timers.md). Both are described screens,
bundled in the client build; see [A2UI](../technical/a2ui.md).

Status: started. The layout of both areas on the phone is chosen. The
screens are drawn in
[the component library](components/README.md), level 3.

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
- **A touch on a row opens the entry as a screen of its own,** as in
  "16. Shopping list" of [the phone mockup](mockups/phone.html).

### The timers area

- **The timers area is one stream with three section labels: Timers,
  Alarms and Reminders.** Every item is a card in its row form. A timer
  has its one small button, an alarm has a toggle at its end, and a
  reminder has its time at its end. This is "A. Sections" on
  [the timers area board](examples/timers-area-board.html).
- **One "New" button, in the accent, floats above the tab bar** and
  offers the three kinds.

## Open questions

None at the moment.
