# Mockups

The low-fidelity mockups of each client. Part of
[the visual design](../README.md).

Status: the layouts were agreed by the owner on 28 November 2026. On
29 November 2026 the five mockups were drawn again from the approved
core components of the [component library](../components/README.md). On
30 November 2026 they were drawn again from the approved composed
components as well, and the owner agreed to that redraw. What is not decided is drawn as plainly as
possible, and its note says "Not decided".

## What a mockup is

- **A mockup shows layout and content:** which regions a screen has, what
  is in them, and what matters most. It does not show polish.
- **The look comes from the design language.** Every mockup is drawn with
  the [tokens](../tokens.md) and the core and composed components of the
  [component library](../components/README.md), so a change to a token
  or a component changes every mockup. What stays local to a mockup is
  the layout of whole screens (the launcher window, the three-column
  layout, the stage, the call screen, the idle screen) and the frames the
  screens are drawn in. Both belong to level 3 of the library, the
  screens. The notes under a screen are styled by `.note` in
  [mockup.css](mockup.css).
- **Each screen has notes** under it that say what each region is and how
  it behaves. They are written for whoever builds the screen, person or
  agent.
- **The five mockups are agreed** as the layouts to build from. A part
  whose note says "Not decided" is not agreed by being drawn.
- **The screens pages of level 3 replace a mockup's screens once they are
  approved.** For the assistant, the call, the stage and the chat, see
  [the talking screens](../talking-screens.md).
- **A mockup is a web page.** Open it in a browser. It needs the internet
  once, to load the typeface.

## The mockups

| Mockup | Client | Screens |
|---|---|---|
| [desktop.html](desktop.html) | [Desktop client](../../technical/clients/desktop.md) | 17: the launcher before typing, results, the clipboard, talking to the assistant, a card as a sheet, notification cards, Notifications, more actions, the clipboard's actions, the tray menu, the settings view, searching the settings, unsaved changes, where it opens, the account switch, home out of reach (two) |
| [phone.html](phone.html) | [Phone app](../../technical/clients/mobile.md), personal | 28: set-up choice, sign-in, the code, Overview, a notification arriving, a notification held, Timeline, the assistant, Chat, the call (three), a card as a sheet, all areas, changing the bar, a list, the clipboard (two), the settings in three levels, chat text size, the accent, the wheel, changed settings, unsaved changes, waiting, home out of reach (two) |
| [tablet.html](tablet.html) | [Phone app](../../technical/clients/mobile.md), household | 16: idle, a notification, the stage with and without its column, an answer with a large card, the card as a row, a sheet, a recognised person, the conversation closing, an approval prompt, an unrecognised voice, the one screen that darkens, home out of reach, the settings, set-up (two) |
| [admin.html](admin.html) | [Admin panel](../../technical/clients/web-admin.md) | 18: devices, a device's settings and accent, unsaved changes, people, a character, appearance, the wheel, wallpaper galleries, a destination without a list, search, the request list, one request, the audit log, first-run setup (two), medium and narrow width |
| [voice.html](voice.html), the talking screens in a browser | [Web app](../../technical/clients/web-voice.md) | 12: the set-up choice, a guest talking at once (dropped, decision 2583), the call (two), a card as a sheet, the call folded into chat, the stage with and without its column, without blur, microphone blocked, home out of reach, the reset in the settings |

The frames the screens are drawn in are in [mockup.css](mockup.css).
The settings screens of the desktop mockup (11, 12, 13 and 17) are drawn
in a wide frame, 1200 by 640, with the window 1120 by 600. Every frame of
the tablet mockup is a true 1280 by 800 tablet, shown at 75 percent (the
small ones in the frames of a page smaller still).

## Open questions


