# Desktop client

How the look applies to the desktop client. Part of
[the visual design](README.md). What the client does is in
[the technical design](../technical/clients/desktop.md).

Status: agreed.

## Design

- **The launcher is clear glass,** about half see-through, over whatever
  is on the desktop. See [glass](glass.md).
- **The launcher is built first,** with the glass and the figure, and a
  long list beside it. A list of 100,000 items is an example, not a
  target. See
  [speed targets](../technical/clients/desktop.md#speed-targets).
- **The launcher has more than one layout, and the content decides.**
  Where a preview helps, as in the clipboard, the window is wide with the
  list on the left and a preview of the selected row on the right. The
  clipboard view is two columns, drawn in section 3 of
  [the desktop mock-up](mockups/desktop.html), and the launcher window is
  540 by 500 in it. Where
  it does not, as in a plain search for actions, the window is a list
  only. These are "Wide with a preview" and "Classic window" on
  [the launcher layout board](examples/launcher-layout-board.html).
- **Under the search field is a row of chips:** the person's four areas
  and "All". A chip opens its area. Tab moves to the next chip and Shift
  with Tab to the one before, and the launcher can be opened straight
  into an area with a shortcut of that area. "All" opens every area, as in
  the all-areas sheet, shown inside the launcher.
- **A shortcut is always two or more keys together,** such as Ctrl,
  Shift and N. A single letter cannot be a shortcut, since it would be
  typed into the search field. See [the visual design](README.md).
- **Before anything is typed the launcher lists every action.** What is
  running now is on top, such as a timer. Under it are all the actions
  there are, ordered by how often they are used. Suggestions that follow
  what the person is doing may come later.
- **Applications are in that list once they have been started from the
  launcher,** a little lower than actions used as often (decision 1920).
  Each application row shows the application's own icon, in the list and
  in search results alike, and the default application icon when it has
  none that can be found (decision 1921).
- **Talking to the assistant is an action like any other.** It is chosen
  from the list, and a person can give it a shortcut, as for any action.
  The "Talk" row has no key of its own at first. It opens
  [the assistant's window](#the-assistants-window). Tab is not its key,
  since Tab moves between the chips.
- **Push-to-talk with a global shortcut is the default way to start
  talking.** No keys are set for it at first; a person chooses them in
  the settings of the desktop client. Always listening, which takes
  every voice as its owner's (decision 2587), runs only while the computer is unlocked and
  pauses while another application records, is in
  [summoning](../technical/voice/summoning.md#ways-to-start-talking-on-a-desktop).
- **The launcher opens on the screen that holds the pointer.** On Wayland
  it opens on the screen that has focus; on GNOME that needs the
  project's GNOME extension. See
  [the desktop client](../technical/clients/desktop.md#linux-desktops).
- **The launcher closes on a click elsewhere, in every view.**
- **The window grows smoothly.** It is narrow for a plain list and
  widens with a short animation for a view with a preview, and stays
  centred.
- **A person can make the launcher wider, narrower, higher and lower,** by
  dragging its edge, in every view. (reading) It does not get smaller than
  360 by 320. The list, the view with a preview and an area each keep the
  size they were given until the app stops.
- **A view of the launcher has a Back button,** at the left of the search
  line. It goes one view back at once. Esc does that too, after it has
  cleared the words in the search line, and works wherever the keyboard is.
- **Words of a reply that were not sent stay with their notification** until
  they are sent, the person clears them or somebody else signs in.
- **The launcher remembers where it was.** Opened again within about a
  minute, it shows the view and the state it was closed in, such as the list
  that was open. After that it opens in its neutral state.
- **For now only the clipboard has a preview.** The launcher keeps
  several kinds of view, so that a later feature can use the one that
  fits it.
- **A notification appears at the top right of the desktop,** outside
  the launcher, as a clear glass card. Three show, newest on top; further
  ones lie behind the third as a deck, shown by their edges alone, with no
  count. A touch on the third opens them all as one long list anchored at
  the top that scrolls off the foot of the screen; it closes with a
  "Show less" pill, or by itself 8 seconds after the pointer left it
  (decision 2279). This is "Top-right stack" on
  [the desktop notification board](examples/desktop-notification-board.html).
  On GNOME with Wayland this needs the project's GNOME extension. Without
  it the cards show in the main window only, and a ringing timer is a
  notification of the system. See
  [notifications](../technical/clients/desktop.md#notifications) and
  [Linux desktops](../technical/clients/desktop.md#linux-desktops).
- **The settings of the device have a window of their own,** opened from
  the launcher, with Ctrl and the comma there, and from the icon in the
  system tray. Closing it with changes that are not saved asks first: Save,
  Discard or Stay. Esc closes it too.
- **The settings are laid out like the admin panel:** the app's side bar with
  a search field, the groups with their icons and the person at its foot, and
  beside it the page of the chosen group. Both stand on the backdrop. The
  Voice group has its pages in a list beside the open one. See
  [admin panel](admin-panel.md).
- **In a window under 768 px the settings show one thing at a time:**
  first the list of groups with the search, then the page of the chosen
  group with "Settings" at its top to go back. The phone app has the same.
  Esc, and Android's back, go from the page to the list first. What was
  changed stays, and the list has the Save bar too. A window made narrow
  keeps the page that is open.
- **A new version of Heem shows as a bar in the accent colour:** under the
  chips on the launcher's first page, and over the whole window in the
  settings. Both push the content down. The update screen is a view of the
  launcher in one column. See
  [updates](../technical/clients/desktop-updates.md#where-it-shows).
- **The side bar of groups has the `SideBar` component's width:** 240 px
  roomy and 216 px compact (`--side-w`, decision 1989). The page takes the
  rest of the window.
- **The settings groups are Look, General, Voice, Account, Sound and
  Notifications.** Look holds light and dark, density, glass level,
  see-through launcher, reduce motion and the chat text size; Sound holds
  the sounds of a conversation, other sounds and the microphone picker;
  Notifications holds what cards show while the screen is shared, and the
  switch that hides their text; General, Voice and Account are as on the
  board.
- **The microphone picker in Sound chooses the desktop's microphone**
  (decision 1943). It is kept in the desktop's own database, and the
  system's default is used when none is chosen. The voice recording page
  shows the same setting. See
  [the microphone on the desktop](voice-enrolment.md#the-microphone-on-the-desktop).
- **The listening switch and the push-to-talk keys sit on a page in the
  Voice group.** It is one of the pages of the settings,
  with the same controls and Save bar as the others. It is drawn
  in [the listening page](components/screens/listening.html), approved as
  drawn (design A). When the lock state cannot be read, the switch keeps
  the person's choice and the banner says it is not listening. On
  Wayland, "Choose in system dialog" first takes the keys in the app, as
  on X11, and passes them to the GlobalShortcuts portal as the suggested
  keys; the system's own dialog then confirms or changes them. When the
  system changes a key, the page shows the key the system reports. A key
  needs a modifier; only F1 to F24 may be used alone. Where the app
  cannot set the push-to-talk key itself, the page shows the error
  banner. The Push-to-talk group always shows the command
  `heem-client --toggle-microphone` with a Copy button and the line "Add
  this command as a shortcut in your desktop's keyboard settings. Each
  press turns the microphone on or off.", also where the app can set the
  key itself.
- **A change the server denies leaves the unsaved changes.** The person
  may not change that setting, such as a setting of the household for
  someone who is not an admin. Its control goes back to the value before,
  and a banner above the settings says "<name of the setting> was not
  changed. You may not change this setting." with Dismiss. The other
  changes of the save are saved.
- **A notification shows the icon of its kind,** on its card and in its
  row in Notifications: a bell for a notification, a calendar for a
  reminder, a shield with a tick for an approval, a speech bubble with a
  question mark for a question, a timer for a timer, a warning sign for a
  refused change and a sound wave for a voice match report. The icons are
  from the Phosphor set in the assets. The character is never an icon
  (decision 817).
- **It appears with a very short animation.** See [motion](motion.md).
- **It uses the compact density.** See
  [shape and spacing](shape-and-spacing.md).
- **The launcher returns to its neutral state after one minute.**
- **The tray icon's menu holds:** open the launcher, open the assistant, mute
  the microphone, the settings, whether it listens, the state of the
  connection, quit, and the version. The launcher and the mute name their key, such as
  "Open the launcher (Ctrl Space)".
- **(reading) The tray's menu says whether the computer listens, and why
  not:** "Listening", "Listening is paused by Zoom" or "Listening is off".
  Off names its reason when there is one: "the microphone is muted", "the
  computer is locked", "cannot see if the computer is locked", "the microphone
  is not available", "nobody is signed in", "cannot reach home" or "cannot see
  if another app records".
- **"Shortcuts" is a group of the settings,** after Look. A row for each
  command has its keys, Change and Remove, or "Add a key". Under the rows
  are the commands to bind in the desktop's own settings (decision 2341).
- **The last step of the set-up names the launcher's key** in a line on
  the accent: "Open Heem from any app with Ctrl Space" (decision 2340).
- **In the settings Esc first clears a search,** and then closes the window.
- **A notification is answered in the launcher's notification centre,**
  not on the card. The card on the desktop does not take the keyboard.
  The centre is opened like any view, and its rows are used with the
  keyboard like any list.
- **A highlighted row has one main action, on Enter.** For a clipboard
  item that is copying it. For a notification it is opening it to read,
  and a person can set it to acknowledge the notification instead.
- **A mail notification opens its sheet, whose last row "Open in mail"
  uses the system's default mail opener, an application or Gmail.** See
  [email](../technical/server/email.md).
- **Copied HTML is previewed in a sandbox,** with images from the
  internet shown as placeholders. See
  [clipboard](../technical/server/clipboard.md#copied-html).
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
- **(reading) Talking is in the assistant's window,** not in the launcher:
  there is no chat bar in place of the search line. Typed chats are in the
  launcher, see [the areas](#the-areas-in-the-launcher).
- **The search line has a row of chips under it,** the person's four areas
  and All. The list shows "Running now" first, then every action with its
  keys at the end, and the highlighted row shows Enter. The foot has the
  person at its left and the keys of the view at its right.
- **The panel of more actions is a menu in groups:** what every item can
  do, what this kind can do, and Delete last, in the danger colour. Each
  action shows its Ctrl key.
- **The tray icon is the solid small form of the logo,** in one colour
  that follows the system tray. It is drawn from the butterfly figure, in
  the drawing "A Chibi Front" (decision 1793). While the microphone is
  muted it is a white slashed microphone on the danger colour, and that is
  the only sign outside the app (decision 2342).
- **The account switch shows the people as photos in their rings, and then
  asks for a passcode.** Where the accounts on a shared computer come from
  is for the technical design.

## The areas in the launcher

The launcher holds every area, as Raycast holds its commands. There is no
main window with areas on a person's computer.

- **An area is a set of actions, not one page.** Each is found in the
  search. "Chats" lists the conversations and "New chat" starts one;
  "Lists" lists the lists and "New list" makes one. (reading) A list or a
  recent chat is an action of its own too, such as "Wish list".
- **Enter or a click on a row of such a list opens that one.** Esc and Back
  go from it to its list, and from the list to the launcher's first page.
- **What is open stands under the search line and the chips,** with Back at
  the top left. The window gets wider for it: 760 by 560. Beside an open
  list or chat is the column of all of them.
- **Ctrl N makes a new one** in the lists and the chats.
- **The keyboard goes into what was opened:** to the bar of a chat, and in any
  other area Tab goes through it. Words typed in the search line over an open
  area search the first page.
- **An opened chat keeps its assistant,** also when another one is spoken to
  meanwhile. Words that home did not take come back in the bar, with a notice.
- **A chat whose assistant is gone can be read,** and says so; its bar is off.
- **Overview is the launcher's first page:** what is running, and the actions
  by use. **Notifications** is the list of all notifications. (reading) It
  also holds the reports to review and the changes that were refused.
- **Heem's icon opens the launcher** once the set-up is done. The window of
  the set-up makes way for it at the end.
- **The four chips are changed in the launcher:** "Change the four chips", or
  Edit in the sheet of all areas. (reading) A touch on one of the four chooses
  that place, and a touch on another area or a list puts it there.
- **"Admin panel" is an action** that opens it in the browser, signed in.
- **When home does not know the computer any more,** the first row is "Set up
  this computer again".
- **(reading) Where the desktop shows no cards of Heem,** such as GNOME on
  Wayland without the extension, the main window stays, with the areas and the
  cards. The icon opens it there.

## The assistant's window

The assistant has a window of its own, apart from the areas and the
settings, in three sizes. This holds for a person's own computer; a
household computer keeps its full screen.

- **The bar:** a small preview of the assistant on the left, its name and
  its state, such as "Listening", and Mute, Larger and Close on the right.
  Larger opens the small window. An option, off by default, shows the
  words it says in place of the state, in a longer bar.
- **The small window is an upright card:** the name and the state at the top
  left, the buttons of the window at the top right, the figure large in the
  middle, and Mute and End with their words at the foot. It has no chat.
- **The large window** has the figure and the chat, and a person can resize
  it. When it is wider than it is high the chat is at the right of the
  figure; when it is higher than it is wide the chat is under it.
- **One size becomes another at once,** without an animation.
- **At rest it says "Ready",** and one button on the accent starts a
  conversation: "Start a conversation" in the small and the large window,
  and a microphone in the bar.
- **"No microphone" and "No speaker" take the place of the state,** with a red
  dot, while the assistant cannot hear the person or cannot be heard
  (decisions 2427 and 2428).
- **"Talk to" and "Ask" in the launcher, and the assistant's line in the tray
  menu, open the size that was used last.**
- **One tap on the button, or on the figure, starts a conversation.** It is
  open until the person presses the button again or ends it.
- **While the window is closed, the bar appears at the top right as the
  sign that the assistant hears you,** at once for the push-to-talk key and
  the button, and after the wake word. It goes away when the assistant
  stops listening, so a person sees whether it still does (decision 2442).
  Speech that is not for the assistant shows nothing (decision 1425).
  A person who closed the window to keep talking gets no bar until the next
  conversation.
- **The bar stays on top of other windows; the small and the large window do
  not.** Each can be changed in the settings. On Wayland the desktop
  decides.
- **(reading) It is called a conversation, not a call,** everywhere a person
  reads it on the desktop.
- **What closing the window does during a conversation is a setting,** in
  the settings group "Assistant window": "Show the bar", which is the
  default; "Close, and keep talking"; or "End the conversation".
- **(reading) Closing the bar ends the conversation.**
- **The app starts when a person logs in to the computer,** in the tray and
  without a window. This is on by default and can be switched off in the
  settings: "Start Heem when you log in". (reading) While nobody is signed in
  to Heem on the computer, the window opens, with the set-up.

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

## The details of the launcher parts

The details of the launcher head, results, foot, action panel and
clipboard item are decided as drawn. They are written out in
[components](components.md#the-composed-components).

- **The keyboard stays in the search line** while Up and Down move the
  highlight. Tab goes through the chips and back to the line, Left and Right
  move between chips, and Esc steps back one level at a time: it clears the
  words, leaves the area, then closes the launcher.
- **A word that matches nothing leaves one row, Ask Juno, with Enter on
  it.** A search inside an area, such as the clipboard, does not fall back
  to the assistant.
- **The foot's hints** are the keys of the open view, and Esc says Clear while
  a search is typed. While home cannot be reached a warning chip after the person's
  name counts the changes that wait. When the window is narrow the hints drop
  from the end: Esc, then Ctrl K, and Enter stays last.
- **The banner in the launcher says "Home cannot be reached. Copy from
  14:02." with Try again.**
- **The action panel has a search line only where it holds more than eight
  actions,** and no line by touch. An action that cannot work now is dimmed
  with its reason under its name. The timer's keys are Ctrl and P for
  Pause, Ctrl and the plus sign for Add 1 minute, and Ctrl and Backspace for
  Cancel. The panel is 320 wide and the tray icon's menu 256. A long name
  wraps by touch and is cut with dots with a keyboard.

## Open questions

- What does "conversation as call instead of call" mean?
  Reading: a person reads "conversation" everywhere on the desktop where it
  says "call" now.
- What does closing the bar do?
  Reading: it ends the conversation.
- Does the launcher still get a chat bar of its own (decision 687)?
  Reading: no, the assistant's window takes its place.
- What does the tray's menu say about the listening?
  Reading: "Listening", "Listening is paused by Zoom" or "Listening is off",
  with the reason when the person did not choose it.
- What shows at login when nobody is signed in to Heem?
  Reading: the window with the set-up.
- How small can the launcher get, and how long does it keep the size a
  person gave it?
  Reading: 360 by 320, and until the app stops.
- Which actions does each area get in the launcher?
  Reading: a list and "New" for Chat, Lists and Timers, and one action per
  list and per recent chat.
- What becomes of the reports to review and the refused changes of the
  Overview page?
  Reading: they move to "Notifications".
- What does a chat that is opened again show of its cards?
  Reading: its words, and only the cards of this run of the app. Cards are
  not kept with a chat.
- Does the main window go away too where the desktop shows no cards of Heem?
  Reading: no, it stays there with the areas and the cards, until the
  extension runs.
- How does a person change the four chips without the main window?
  Reading: in the launcher's sheet of all areas, with Edit.
