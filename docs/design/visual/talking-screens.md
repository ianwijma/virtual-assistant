# The assistant, call and chat screens

The screens on which a person meets an assistant, drawn at every width.
Part of [the visual design](README.md). They are level 3 of
[the component library](components/README.md), built from its core and
composed components.

Status: the four screens are approved by the owner, at every width, as
drawn on their pages (2 December 2026).

## Design

| Screen | What it draws | State |
|---|---|---|
| [Assistant](components/screens/assistant.html) | The assistant screen at every width, with the Chat button and the glass column | Approved |
| [Call](components/screens/call.html) | The call on a phone, and the folded call | Approved |
| [Stage](components/screens/stage.html) | The stage from 600 wide, with its glass column | Approved |
| [Chat](components/screens/chat.html) | The chat at every width, with the list of conversations | Approved |

- **The screens pages replace the mockups for these screens.** Where a
  mockup in [mockups/](mockups/README.md) differs (the call without a
  tab bar, the small whole figure in the folded call, the earlier flat
  figure), the screens page holds.
- **There are four screens:** the assistant screen, the call with its
  folded form, the stage, and the chat. What each holds is in
  [phone](phone.md), [tablet](tablet.md),
  [assistant visuals](assistant-visuals.md) and
  [components](components.md).
- **Across the four pages the screens are drawn at** a phone of 390
  wide, medium widths of 600 and 820, a tablet of 1280 by 800, a laptop
  of 1440 by 900 and a monitor of 2560 by 1440. The call is drawn only on
  the phone, since it exists below 600; the stage from 600 up. The
  household tablet's size is on the stage page only, since the assistant
  screen and the chat at that width are those of the laptop.
- **The screens draw the real figure.** The butterfly, the default
  assistant, stands in for every character. The pictures are stills of
  the built figure, in
  [components/screens/figure](components/screens/figure).
- **A personal wide screen shows the same stage as the household
  tablet,** in the compact density. See
  [the stage column page](components/composed/stage-column.html).
- **The stage starts at 600 wide.** The call screen is only for a screen
  below 600. A call folds at every width.
- **On a personal screen of medium or wide width the side bar is not
  shown during a call or on the stage.** A button at the top left of the
  stage shows the side bar, which slides in from the side over the stage,
  and hides it again. A household tablet has no side bar on the stage.
- **The stage behind the slid-in side bar is dimmed,** as behind a sheet.
  A touch outside the side bar, or the button, hides it.
- **On a wide screen (600 and up), picking another area in the side bar
  during a call folds the call.** The call keeps running, folded, and the
  picked area shows. Unfolding the call returns to the stage. The folded
  call is a small card in the side bar, above the person.
- **The card has two rows:** the assistant's face, name and state, and
  under them Mute and End. A touch anywhere else on the card unfolds the
  call. In the rail of icons (600 to 899) it is the face, Mute and End
  under each other, with no words.
- **On a narrow screen the folded call stands above the tab bar** in every
  other area, so a person always sees that the call is on. Chat keeps it
  at its top.
- **Settings shows the folded call too,** as a row under the page, at
  every width. A call never runs without its Mute and End in sight.
- **The folded call shows the live face of the figure,** the head alone,
  in a circle.
- **A call that ends or is lost while another area is open** takes the
  card away and leaves the area open.
- **The assistant screen at a medium and a wide width is the figure
  alone,** as on the phone: the figure large in the room beside the side
  bar, its name and state, and the one line on how to start. A Chat
  button on this screen shows and hides the glass column with the
  conversation and the field to type, as Chat does on the stage. The
  column is hidden at first.
- **On the assistant screen at a medium and a wide width the Chat button
  is a round button under the figure,** and the assistant's name with its
  caret stands at the top left.
- **The chat at a medium and a wide width has a list of conversations:**
  the side bar, then a column that lists earlier conversations by day,
  then the thread. At a medium width the side bar becomes the rail of
  icons, as the three-level rule says.
- **A "New conversation" button stands under the list of conversations:**
  at the foot of the list column on a medium and a wide width, and under
  the list on a phone.
- **At a medium and a wide width the assistant's name with its menu
  stands at the top of the thread column.**
- **With several assistants, the name in the top bar opens a menu of the
  assistants,** on the assistant screen and on the chat.
- **A touch on the person's chip during a call only reports the wrong
  match.** The menu has one item, "This is not Alex", with the person's
  name. The assistant then carries on by its rules for a voice it does
  not recognise. There is no list of other people and no "Carry on as a
  guest" item. Drawn on
  [the call header page](components/composed/call-header.html).
- **On a narrow screen the tab bar stays during a call.** The round
  buttons Mute, Chat and End sit above it. The agreed phone mockup, which
  draws the call without the bar, is redrawn on the screens pages. The
  tab bar also stays under the folded call: it is at the foot with Chat
  selected, and the field to type sits above it, as in the unfolded call
  and the chat.
- **On a narrow screen the chat opens on the latest conversation.** A
  back link in the top bar leads to the list of conversations, as the
  levels do at one column.
- **On a very wide screen the stage fills the window.** The column stays
  400 wide against the far edge. The figure grows with the height of the
  window and stands in the middle of the room beside the column.

- **Before a call the state line of the assistant screen says "Ready",**
  at every width. "Listening" is shown only once the assistant hears a
  request.
- **A conversation is not deleted by default.** The chat keeps its text
  and a person can always continue an old conversation.
- **An option, off by default, archives old conversations.** A
  conversation that has not been touched for a month, or for a time that
  can be set, is archived first and deleted later. Only an admin
  switches it on, and it holds for the whole household.
- **Continuing an old conversation starts again from its kept text.**
- **A new conversation starts with the "New conversation" button,** or by
  itself when the person speaks or types after the earlier one has
  stopped.
- **The hint in the chat bar's field is "Message" and the assistant's
  name,** for example "Message Juno", on every screen that has the bar.
- **Picking another assistant from the menu on the name shows that
  assistant's own conversation.** The screen starts empty after a switch.
- **A person picks another assistant after the call, not during it.**
  While a call or a spoken conversation is on, the name has no menu. A
  spoken conversation is on from the first words that are heard until it
  closes, also on a desktop, where it does not open the stage. The call
  keeps its assistant until it ends, also when that one is taken off the
  device meanwhile.
- **A switch while an answer comes in is made at once.** The earlier
  assistant finishes out of sight: the rest of its answer, and its cards,
  do not show in the conversation of the new one. A person who goes back
  finds the whole answer. What an assistant said while another one was
  shown is kept until it has been shown.
- **Speaking to another assistant shows that assistant,** by its wake
  phrase or with the push-to-talk key, so its answer stands under its own
  name. It stays until another one is picked or spoken to. This is not a
  pick: it does not change "the last one picked".
- **A conversation with the push-to-talk key has End where a call has
  it:** beside Chat on the assistant screen, and in every other area and
  in Settings on the card or row of the folded call. The same holds for a
  wake word on a device that does not open the stage for it. Between two
  requests the card says "Ready", as the microphone is closed then.

## Open questions

- Where does an archived conversation show, and how long after it is
  archived is it deleted?
