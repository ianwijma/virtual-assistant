# The assistant, call and chat screens

The screens on which a person meets an assistant, drawn at every width.
Part of [the visual design](README.md). They are level 3 of
[the component library](components/README.md), built from its core and
composed components.

Status: being drawn. The narrow call, the stage on a tablet and the
narrow chat are agreed as [mockups](mockups/README.md). The questions on
the widths are answered; the screens pages are being drawn.

## Design

- **There are four screens:** the assistant screen, the call with its
  folded form, the stage, and the chat. What each holds is in
  [phone](phone.md), [tablet](tablet.md),
  [assistant visuals](assistant-visuals.md) and
  [components](components.md).
- **Each is drawn at the four sizes of the design,** and at one medium
  width: a phone of 390 wide, a medium screen of 820 wide, a tablet of
  1280 by 800, a laptop of 1440 by 900 and a monitor of 2560 by 1440.
- **The screens draw the real figure.** The butterfly, the default
  assistant, stands in for every character. The pictures are stills of
  the built figure, in
  [components/screens/figure](components/screens/figure).
- **A personal wide screen shows the same stage as the household
  tablet,** in the compact density. See
  [the stage column page](components/composed/stage-column.html).
- **The stage starts at 600 wide.** The call, with its folded form, is
  only for a screen below 600.
- **On a personal screen of medium or wide width the side bar is not
  shown during a call or on the stage.** A button at the top left of the
  stage shows the side bar, which slides in from the side over the stage,
  and hides it again. A household tablet has no side bar on the stage.
- **The assistant screen at a medium and a wide width is the figure
  alone,** as on the phone: the figure large in the room beside the side
  bar, its name and state, and the one line on how to start. A Chat
  button on this screen shows and hides the glass column with the
  conversation and the field to type, as Chat does on the stage. The
  column is hidden at first.
- **The chat at a medium and a wide width has a list of conversations:**
  the side bar, then a column that lists earlier conversations by day,
  then the thread. At a medium width the side bar becomes the rail of
  icons, as the three-level rule says.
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
  draws the call without the bar, is redrawn on the screens pages.
- **On a very wide screen the stage fills the window.** The column stays
  400 wide against the far edge. The figure grows with the height of the
  window and stands in the middle of the room beside the column.

## Open questions

- The chat lists earlier conversations. What is kept of a conversation
  for that list and for how long, and what starts a new one? The design
  says a conversation is remembered for a short time only: 2 minutes, and
  at most one hour.
- On a narrow screen, how is the list of conversations reached from the
  chat?
  Suggested answer: the chat opens on the latest conversation, and a back
  link in the top bar leads to the list, as the levels do at one column.
- Does the tab bar also stay under the folded call on a narrow screen,
  with the field to type above it?
