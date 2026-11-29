# Admin panel

How the look applies to the admin panel. Part of
[the visual design](README.md). What the panel does is in
[the technical design](../technical/clients/web-admin.md).

Status: agreed.

## Design

- **The layout follows Apple's Settings, in three columns.** The first is
  a narrow glass side bar with the search field and the destinations,
  each with an icon. The second is a plain list of what the chosen
  destination holds, such as the assistants, with a way to add one at
  its bottom. The third is the page of the chosen item, with its path
  above it. Every step stays in view. This is "Three columns, calmer" on
  [the third admin layout board](examples/admin-layout-board-3.html).
- **On a narrower screen fewer columns are in view.** See
  [the visual design](README.md).
- **Before an item is chosen, the third column is quiet:** it shows a
  short summary of the destination.
- **Little is shown at once.** A page shows the high-level things first.
  Detail is one step further in. Every setting can be reached, and none
  is hidden for good, but a person is not shown everything at once.
- **Settings can be searched.** A search field finds any setting by its
  name and leads to it. The results take the second and third columns as
  one wide list.
- **A destination without a list of items has two columns.** For
  Speech or Feedback, the second column is left out and the page takes
  the room.
- **It shows the accent of the person signed in,** and the household's
  before anyone is signed in.
- **The audit log offers Undo for every change that can be undone,** also
  after a later change. Undo sets the field back to the value it had
  before that change. A change that cannot be undone has no button, and
  says why.
- **Only admins can open the request timeline,** which shows the first
  words a person said.
- **The page of an assistant shows the character beside its settings,**
  as in "Preview and form" on
  [the admin form board](examples/admin-form-board.html).
- **The list of requests shows a small strip in each row,** made of the
  steps of that request, so that a slow request stands out in the list.
- **The page of one request shows each step as a bar,** placed where it
  fell in time. Steps can run at the same time, and bars show that. These
  are the list of "One strip" and the page of "Bars" on
  [the admin log board](examples/admin-log-board.html).
- **The first-run setup follows Apple's first setup of a device.** It
  opens with a welcome in which the assistant's figure says "Hello". Around
  the figure the greeting is shown in a fixed handful of languages, for
  show, whatever languages the setup itself is offered in. These are "Hello, with the figure" and
  "Hello, in the household's languages" on
  [the welcome board](examples/welcome-board.html), together. Each step is then one calm
  pane, centred on the backdrop: a round symbol, a large title, a short
  sentence, the few fields or choices, a quiet link for the alternative,
  and one wide Continue button at the bottom. Five dots across the top
  show the steps, with a back arrow at the top left. This is "Apple
  pane, dots on top" on
  [the second setup board](examples/setup-board-2.html).
- **The setup of a new device is the same design.** A phone, a tablet or
  a desktop that joins the household is set up with the same panes, in
  the density of that device.
- It uses the compact density. See
  [shape and spacing](shape-and-spacing.md).
- **The figure in the welcome is that of the default household
  assistant.**
- **The language is chosen on the welcome itself.**
- **The page of a device also holds** its name, room and kind, vibration
  on a phone, the size of the chat's text, and what it is signed in as.
- **The page of a person holds** their name, photo, email address, role,
  accent, devices and assistants. "Invite a person" opens a sheet for an
  email address and a role.
- **The pictures of a gallery change every 5 minutes at first,** set per
  gallery from one minute to a day. Photos in the common formats can be
  added; they are scaled down and cropped to fill the screen, with the
  centre kept.
- **The Speech page holds** provider, language and voice, the sensitivity
  of the wake word, and a button to test each. Small changes may follow
  from the earlier voice assistant.
- **Undo is offered for a changed setting, accent, pinned areas and a
  renamed thing.** It is not offered for removing a person or a device,
  for an approval, for anything that was sent, or for deleted data. The
  log is filtered by person, by kind of change and by date.
- **A request in the log is an item of the list with a small strip of its
  steps under it, the slowest step in the accent.** The page of one
  request shows every step as a bar on a line of time, with its name and
  how long it took.
- **The audit log has one entry per change:** the person's avatar, what
  changed in plain words, the old value struck through and the new one,
  who and when, and Undo at its end or the reason where it cannot be
  undone. Filter chips above are for the person, the kind of thing and
  the time, and a label marks each day.
- **The gallery of pictures is a grid with an add tile at its end;** the
  devices that use it show as chips, and removing a gallery is among the
  dangerous actions at the end of its page.
- **The page of an assistant has the character card beside its
  settings,** which stays in view while they scroll.
- **At the width of a phone the destinations are a plain list under the
  search field.**
- **A new device is set up in five short steps:** a welcome; finding the
  home server; personal or household; signing in with an email address and
  a code in six boxes, or an invite code; and a last pane for its name,
  its room and the microphone. A code that is refused or has run out
  shakes, says why in one line, and offers to ask an admin for a new one.

## Open questions

- Is a table for logs needed at all? Requests and the audit log are drawn
  as rows, and the Summoning and Admin access logs are not drawn. Drawn on
  [the request timeline page](components/composed/request-timeline.html)
  and [the audit log page](components/composed/audit-log.html).
  Suggested answer: No table for now.
- Does the list of requests mark a request that composed a screen?
  Suggested answer: Yes, a small sparkle in the accent after the name on
  the row, and a line with a link on the page of the request.
- How does a failed request show in the log of requests?
  Suggested answer: The word Failed in the danger colour.
- What does a change that was undone look like in the audit log?
  Suggested answer: It stays in the list, dimmed, with the word Undone,
  and a new entry says “Alex undid: …”.
- Can an undo in the audit log itself be undone?
  Suggested answer: No. The entry of the undo has no button. To go back,
  the person makes the change again, as a new change with its own Undo.
