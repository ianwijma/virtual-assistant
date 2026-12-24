# Phone app

How the look applies to the phone app in personal use. Part of
[the visual design](README.md). What the app does is in
[the technical design](../technical/clients/mobile.md).

Status: agreed.

## Design

- **The app has several main screens, and no fixed first one:**

| Screen | What it is |
|---|---|
| Overview | A feed of what is running and what just arrived, with the assistant in a card |
| Assistant | The character has the screen, ready to be talked to |
| Timeline | Everything of today in one stream, newest first |
| Chat | The conversation with an assistant as text |

- **The Timeline's icon, on the bar and in All, is ClockCounterClockwise:**
  a clock with a turning arrow.

- **A floating glass tab bar joins them.** This is "Tab bar" on
  [the phone screens board](examples/phone-screens-board.html).
- **A person chooses what is on the bar.** It has four buttons that the
  person sets, and one fixed button at its end. The fixed button opens an
  overview of every area: the lists, the clipboard, the settings and any
  module added later. It is at the end in the direction of reading, so it
  is on the other side in a language read from right to left. The designs
  this came from are on
  [the phone areas board](examples/phone-areas-board.html).
- **The overview of all areas is a sheet that grows from that button.**
  It is a thick glass sheet over the lower part of the current screen,
  with the areas as a grid of icons, and the screen stays visible above
  it.
- **The bar is changed in that sheet.** An Edit button turns the four
  buttons of the bar into numbered slots. A touch on a slot selects it,
  and a touch on an area puts it there. This is "A sheet that grows from
  the button" on
  [the second phone bar board](examples/phone-bar-board-2.html).
- **On Android the background runs behind the status bar and the
  navigation bar, and the content keeps clear of both.** The screen
  resizes so the keyboard never covers the focused field. Carried from
  [the Android build](../technical/clients/mobile.md#the-android-build).
- **The Overview has no greeting.** Under the top bar is the card of the
  assistant and then the list, which scrolls.
- **"Settled" is open,** as at every width, with a label for each day.
- **A notification enters the top of the Overview's list.** See
  [the visual design](README.md).
- **A touch on a clipboard item copies it to the phone.** Holding it
  opens the item, with what else is known about it.
- **A new person's four are Overview, the assistant, Timeline and
  Chat.**
- **Anything can be one of the four:** an area, a single list such as
  Shopping, and later a screen of a module.
- **A person chooses which screen the app opens on,** in the settings of
  the app on that device.
- **Talking to an assistant shows the whole figure by default.** The
  character stands on the screen, as on the tablet. See
  [assistant visuals](assistant-visuals.md). Before a call its state
  line says "Ready"; "Listening" is shown only once the assistant hears a
  request.
- **What the assistant shows pops up as a sheet** low on the screen,
  such as a list, and everything behind it is dimmed, the figure
  included.
- **Talking is like a call,** as in the ChatGPT app. The figure has the
  whole screen above the tab bar, which stays, and there are three round
  buttons just above the bar: Mute, Chat and End. This is "Three buttons"
  on [the call controls board](examples/call-controls-board.html). See
  [the talking screens](talking-screens.md).
- **With several assistants, the name in the top bar opens a menu of the
  assistants,** on the assistant screen and on the chat.
- **The chat opens on the latest conversation.** A back link in the top
  bar leads to the list of conversations, as the levels do at one
  column. See [the talking screens](talking-screens.md).
- **What is said can also be shown as text.** A person can switch on a
  line of text under the figure, with the words of the moment in full
  strength. It shows what the assistant says, not what the person says. It is off unless switched on. This is the line of "Three
  buttons and a line of text" on the same board.
- **The call folds into the chat.** Switching to the chat does not leave
  the call. The figure shrinks into a glass header at the top, with its
  name, a sign of the sound level, and small buttons to mute and to end.
  The rest of the screen is the conversation as text, live, with a field
  to type in. The tab bar stays under it, with the field to type above
  it. A touch on the header returns to the full figure. This is
  "The call folds into the chat" on
  [the third phone conversation board](examples/phone-talk-board-3.html).
- The designs these came from are on
  [the phone home board](examples/phone-home-board.html) and
  [the phone conversation board](examples/phone-talk-board.html).
- It uses the roomy density. See
  [shape and spacing](shape-and-spacing.md).
- **The sheet of all areas scrolls** when there are more than fit.
- **The fixed button shows a grid icon with the word "All".**
- **The line of text is switched on with a button on the call screen,**
  and the app remembers it.
- **A new notification stays at the top until it has been seen,** also one
  that needs no answer.
- **The app says that notifications can be late while the phone is not
  connected.** See
  [notifications and routing](../technical/server/notifications-and-routing.md#a-phone-with-the-app-closed).
- **The sheet of a clipboard item shows its whole content, and where and
  when it was copied.** Its buttons are the actions of the desktop: Copy,
  Open, Save to a file, Pin, Send to a device and Delete.
- **The Timeline is a rail with the times at its left.** What is coming is
  above a "Now" mark and what happened is below it, dimmed.
- **The phone's menu of a held row is the panel of more actions, without
  keys.** A clipboard item is a row with the icon of its kind, its first
  words and when it was copied, and a pin on a pinned one.

- **The row of a clipboard item has two lines on a phone:** the text, and
  under it where and when it came from. While home cannot be reached Send
  to a device in its sheet is dimmed. An item copied from a password
  manager is hidden, and pinned items stay in time order with the pin mark.
- **On an empty day the Timeline keeps the Now mark** with one sentence under
  it, opens at Now, and runs newest first on each side.

- **While home cannot be reached the character looks as usual.** It is
  drawn from the figure kept on the phone, in its chosen look, and is not
  greyed out. It does not listen, since speech needs home. When the
  person opens the assistant, the character shows its reaction to the
  event "home not reachable", such as a puzzled tilt of the head, beside
  the one line that says it cannot reach home. This follows "As quiet as
  possible" in [components](components.md).
- **On the Overview the assistant's card stays while home cannot be
  reached.** Its second line says that home cannot be reached, in place of
  the hint to tap or speak.
- **A change that waits to be sent sits on the Timeline among what
  happened, at the time it was made,** while home cannot be reached.
- **The area is called Overview at every width.** The side bar says
  Overview and the page head says Overview, with the house icon.
- **The Overview keeps the "Talk to Juno" card at every width.** From 600
  it sits on top of the list, above the three sections, at the list's
  width (at most 640), as a plain card. This is "B" of question 1 on
  [the overview and timeline width board](examples/overview-timeline-width-board.html).
- **"Notifications" stays the name of the hub** in the desktop launcher,
  and of what the Overview holds. Only the area in the phone and tablet
  app is called Overview.

## Open questions

- What does the Timeline row of a waiting change say?
