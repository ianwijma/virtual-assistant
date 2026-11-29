# Desktop client

How the look applies to the desktop client. Part of
[the visual design](README.md). What the client does is in
[the technical design](../technical/clients/desktop.md).

Status: agreed.

## Design

- **The launcher is clear glass,** about half see-through, over whatever
  is on the desktop. See [glass](glass.md).
- **The launcher has more than one layout, and the content decides.**
  Where a preview helps, as in the clipboard, the window is wide with the
  list on the left and a preview of the selected row on the right. Where
  it does not, as in a plain search for actions, the window is a list
  only. These are "Wide with a preview" and "Classic window" on
  [the launcher layout board](examples/launcher-layout-board.html).
- **Under the search field is a row of chips:** the person's four areas
  and "All". A chip opens its area. Tab moves to the next chip and Shift
  with Tab to the one before, and the launcher can be opened straight
  into an area with a shortcut of that area.
- **A shortcut is always two or more keys together,** such as Ctrl,
  Shift and N. A single letter cannot be a shortcut, since it would be
  typed into the search field. See [the visual design](README.md).
- **Before anything is typed the launcher lists every action.** What is
  running now is on top, such as a timer. Under it are all the actions
  there are, ordered by how often they are used. Suggestions that follow
  what the person is doing may come later.
- **Talking to the assistant is an action like any other.** It is chosen
  from the list, and a person can give it a shortcut, as for any action. It has none at
  first.
  Tab is not its key, since Tab moves between the chips.
- **The launcher opens on the screen that holds the pointer.**
- **The launcher closes on a click elsewhere, in every view,** the
  settings included. With unsaved changes in the settings it asks first:
  Save, Discard or Stay.
- **The window grows smoothly.** It is narrow for a plain list and
  widens with a short animation for a view with a preview, and stays
  centred.
- **The launcher remembers where it was.** Opened again within about a
  minute, it shows the view and the state it was closed in, such as the
  settings page that was open. After that it opens in its neutral state.
- **For now only the clipboard has a preview.** The launcher keeps
  several kinds of view, so that a later feature can use the one that
  fits it.
- **A notification appears at the top right of the desktop,** outside
  the launcher, as a clear glass card. Three show, newest on top; further
  ones lie behind the third as a deck, shown by their edges alone, with no
  count. A touch on the third opens them all as one long list anchored at
  the top that scrolls off the foot of the screen; it closes with a touch
  outside, Esc, or a "Show less" pill. This is "Top-right stack" on
  [the desktop notification board](examples/desktop-notification-board.html).
- **The settings of the device are a view of the launcher.** They are
  opened from the launcher, as in Raycast, and the launcher shows them in
  place of its list. They can also be opened from an icon in the system
  tray. There is no separate application for them.
- **The settings are laid out like the admin panel, in three columns:**
  a side bar of groups with a search field, a list of the chosen group's
  settings, and the chosen setting's page with its control and a
  sentence that explains it. The window is larger than the launcher's
  list. See [admin panel](admin-panel.md). This is "Three columns" on
  [the second desktop settings board](examples/desktop-settings-board-2.html),
  and the designs before it are on
  [the first](examples/desktop-settings-board.html).
- **It appears with a very short animation.** See [motion](motion.md).
- **It uses the compact density.** See
  [shape and spacing](shape-and-spacing.md).
- **The launcher returns to its neutral state after one minute.**
- **The tray icon's menu holds:** open the launcher, the settings, the
  state of the connection, and quit.
- **In the settings Esc first clears a search,** and then returns to the
  list.
- **A notification is answered in the launcher's notification centre,**
  not on the card. The card on the desktop does not take the keyboard.
  The centre is opened like any view, and its rows are used with the
  keyboard like any list.
- **A highlighted row has one main action, on Enter.** For a clipboard
  item that is copying it. For a notification it is opening it to read,
  and a person can set it to acknowledge the notification instead.
- **More actions open in a panel, with Ctrl and K,** as in Raycast. The
  arrow keys move through it, and Esc returns to the search field. For a
  notification the actions are such as reply, acknowledge, delete and
  snooze until a later time, such as tomorrow morning.
- **The notification centre has three sections:** what needs attention,
  which holds new ones and snoozed ones that are back; what is being
  worked on; and what is settled.
- **A question from an assistant stays on screen until it is answered or
  dismissed.** An approval with a deadline is marked expired when the
  time passes. See [approvals](../technical/server/approvals.md).
- **The order of the actions follows this device's own use,** with recent
  use weighing more. Nothing is sent to the server.
- **While a person talks to the assistant the launcher widens:** the
  character stands on the left at about a third of the width, and the
  conversation and the field to type are on the right.
- **The tray icon is the solid small form of the logo,** in one colour
  that follows the system tray.
- **The account switch shows the people as photos in their rings, and then
  asks for a passcode.** Where the accounts on a shared computer come from
  is for the technical design.

## The keys for actions

- **Every action has a key combination with Ctrl,** shown beside it in
  the panel of more actions. The combination also works on the
  highlighted row without opening the panel.
- **The same letter means the same action in every view,** so that a
  person learns it once. An action that a row does not have does
  nothing.
- **A person can change every combination.**
- **While text in the search field is selected, Ctrl with C copies that
  text,** as anywhere. Otherwise it copies the highlighted row.

| Keys | Action | Examples |
|---|---|---|
| Enter | The main action of the row | Copy a clipboard item, open a notification, run an action |
| Ctrl K | Open the panel of more actions | |
| Ctrl O | Open | A link in the browser, a file, an item in full |
| Ctrl S | Save to a file | A copied image or text, to a place on this computer |
| Ctrl C | Copy | The row's content |
| Ctrl Shift C | Copy as plain text | A copied text without its styling |
| Ctrl E | Edit | A list item, a timer, a clipboard text |
| Ctrl N | New | A list item, a timer, a reminder |
| Ctrl R | Reply | An email, a question from an assistant |
| Ctrl D | Done | Acknowledge a notification, tick a list item |
| Ctrl L | Later | Snooze until tomorrow morning |
| Ctrl Shift L | Later, at a time to choose | |
| Ctrl P | Pin or unpin | Keep a clipboard item, pin an area |
| Ctrl T | Send to a device | A link or a list to the phone |
| Ctrl Backspace | Delete | |
| Ctrl Z | Undo the last action | |
| Ctrl , | Settings | |

These defaults were chosen by the agent at the owner's request and are
tried out in use.

## Open questions

- Should the desktop launcher use the round chat bar with a send button?
  Drawn on [the launcher head page](components/composed/launcher-head.html):
  when talking to the assistant is chosen, the compact chat bar takes the
  line's place, in its in-column look (a solid field on the control
  ground), and the chips go. This conflicts with the desktop rules, which
  put the field on the right under the conversation in the wide talking
  layout; that layout is a screen of its own.
  Suggested answer: Yes, in its compact form.
- How does the keyboard travel between the search line, the area chips
  and the list of the launcher? Drawn on [the launcher head
  page](components/composed/launcher-head.html).
  Suggested answer: The keyboard stays in the line while Up and Down
  move the highlight in the list, and they work from a chip too. Tab
  goes from the line to the first chip and on through them, and from the
  last chip, All, back to the line. Left and Right move between the
  chips, with no wrap. Enter on a chip opens the area and the keyboard
  goes back to the line. Esc steps back one level at a time: it clears
  the words, then leaves the area, then closes the launcher.
- What does the launcher show when a typed word matches nothing? Drawn
  on [the launcher results
  page](components/composed/launcher-results.html).
  Suggested answer: One sentence, “Nothing matches “zxq”.”, and under it
  one highlighted row, Ask Juno with the words and Enter on it, so the
  keys do not change. The other choice is the sentence alone, saying
  that Enter asks the assistant. When home cannot be reached the row is
  off and says it needs home.
- Does the highlighted row of the launcher keep its own key combination
  beside Enter? Drawn on [the launcher results
  page](components/composed/launcher-results.html).
  Suggested answer: No. It shows Enter only, so the hint is one key and
  never moves. The other choice shows both: the combination, then Enter.
- Which hints does the foot of the launcher show in the settings and in
  talking, and does Esc in talking go back to the search or close the
  launcher? Drawn on [the launcher foot
  page](components/composed/launcher-foot.html).
  Suggested answer: In the settings: Enter Open and Esc Back, and while
  a search is typed Esc Clear. In talking: Enter Send and Esc Back, to
  the search, as the earlier mockup says. A new line in the field (Shift
  with Enter) gets no hint.
- Where does the count of changes waiting to be sent go in the launcher
  while home cannot be reached? Drawn on [the launcher foot
  page](components/composed/launcher-foot.html).
  Suggested answer: In the foot, right after the person's name, as a
  warning chip with a crossed cloud and “3 waiting”, so the person and
  their state sit together and the hints keep the end. The other choice
  is the same chip at the end of the search line in the head. The count
  cannot be pressed and has no hint of its own; the words of a single
  waiting change stay on its row.
- What happens to the hints of the launcher's foot when the window is
  too narrow for all of them? Drawn on [the launcher foot
  page](components/composed/launcher-foot.html).
  Suggested answer: They drop from the end, the least important first:
  Esc, then Ctrl K, and Enter stays last. The name is cut with dots
  before any hint drops. The other choice is to shorten a hint to its
  key alone.
- Where does the signed-in person sit in the foot of the launcher? Drawn
  on [the launcher foot page](components/composed/launcher-foot.html).
  Suggested answer: At the left of the foot in every view: the settings,
  talking and the lists alike.
- Does a search inside an area of the launcher, such as the clipboard,
  fall back to asking the assistant when nothing matches? Drawn on [the
  launcher results page](components/composed/launcher-results.html).
  Suggested answer: No. It says “Nothing on the clipboard matches
  “zxq”.” and offers no row. Only the main search falls back to the
  assistant.
- What does the banner for home out of reach say in the launcher? Drawn
  on [the launcher head page](components/composed/launcher-head.html).
  Suggested answer: The shortened “Home cannot be reached. Copy from
  14:02.” with Try again, since the launcher is narrow. The other
  clients say “Showing the copy from 14:02.”
- Does the action panel have a search line? Drawn on [the action panel
  page](components/composed/action-panel.html).
  Suggested answer: Only where it holds more than eight actions, such as
  a text with the actions that modules add: a line at the top, where
  typing narrows the list and the first match is highlighted. With eight
  or fewer there is no line. By touch the line is left out. The other
  choice is a search line always.
- How does the action panel show an action that cannot work now, such as
  while home cannot be reached? Drawn on [the action panel
  page](components/composed/action-panel.html).
  Suggested answer: The action is dimmed, cannot be reached with the
  arrow keys and its key does nothing, and a second line under its name
  says why, with a crossed cloud: “Home cannot be reached”. The other
  choice is the dimmed action alone, with no reason.
- Which keys do the timer's own actions have in the action panel? Drawn
  on [the action panel page](components/composed/action-panel.html).
  Suggested answer: Ctrl and Space for Pause, which also resumes; Ctrl
  and the plus sign for Add 1 minute; and Cancel the timer takes Ctrl
  and Backspace, as Delete does. The wording of Cancel follows the timer
  card.
- How wide is the action panel? Drawn on [the action panel
  page](components/composed/action-panel.html).
  Suggested answer: 320 wide, and the menu of the tray icon, which is
  the same menu, 256.
- In which order are the groups of the action panel? Drawn on [the
  action panel page](components/composed/action-panel.html).
  Suggested answer: First the actions every item has, then the actions
  of that kind of item, and Delete last, with a divider between the
  groups.
- What happens to a long action name in the action panel? Drawn on [the
  action panel page](components/composed/action-panel.html).
  Suggested answer: By touch a long name wraps onto a second line. With
  a keyboard it is cut with dots on one line.
- What does the All chip open in the launcher? The launcher head page
  asks whether it is every area, as in the all-areas sheet. Drawn on
  [the launcher head page](components/composed/launcher-head.html).
