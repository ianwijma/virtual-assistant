# Voice page

How the look applies to the voice page. Part of
[the visual design](README.md). What the page does is in
[the technical design](../technical/clients/web-voice.md).

Status: moved to after the first release. The design stands and is
folded into that of the app.

## Design

- **The voice page comes after the first release.** The app for phones
  and tablets is the first way to talk to an assistant, since a page
  cannot listen in the background. The voice page is a quick way to reach
  an assistant from a browser, and is added later.
- **It is built from the same component library and core as the other
  clients.** See [voice page](../technical/clients/web-voice.md) and
  [clients](../technical/clients/README.md).
- **It is not a design of its own.** It is the app's talking screen in a
  browser: the same call and stage, the same controls, the same set-up
  screen and the same reset in the settings.

- **The page reuses the design of the phone app.** Talking to an
  assistant is the same call: the figure has the screen, with the same
  buttons, Mute, Chat and End, and the call folds into the chat in the
  same way. See [phone app](phone.md).
- **The page is set up with the same choice screen as other devices:**
  the pane of the setup of a new device that asks whether it is a
  personal or a household device. See [admin panel](admin-panel.md).
- **The page remembers how it was set up,** in that browser. It can be
  reset from the page.
- **The page is set up before it is used.** A browser that is not set up
  shows the choice screen first. The exception is a household that
  allows any browser to reach its guest assistant: there a guest gets in
  without pairing. The microphone also needs HTTPS that the browser
  trusts; without it the guest can type. See
  [networking](../technical/server/networking.md).
- **Where a guest gets in without pairing, a quiet link on the page leads
  to the set-up.**
- **On a wide screen the page is the stage,** as the one folding design
  gives.
- **The set-up pane is the same third step as on any device.**

## Open questions

- How does a person reach the settings of the voice page, which has no
  menu?

