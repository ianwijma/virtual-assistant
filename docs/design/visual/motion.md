# Motion and sound

How things move, and what is heard and felt. Part of
[the visual design](README.md).

Status: agreed. What each toolkit can do is found out during the build.

## Design

- **Motion is fluid and springy,** following Apple's design. Things move
  as if they have weight: a sheet springs into place, a button gives
  under a press, a panel grows from the control that opened it.
- **What opens grows from what was touched.** A sheet, a pop-up or a new
  page grows out of the row, card or button that opened it, so that the
  action is seen to have a result. A card row swells into its sheet with
  a light overshoot. This is "Grows from the row" on
  [the motion board](examples/motion-board.html), and it is used
  wherever one thing opens another.
- **What is on both sides of a change stays on screen.** A part that is
  on the old and on the new screen, such as a title, is not removed and
  drawn again. It moves to its new place while the rest changes.
- **There are two modes: full motion and reduced motion.** Reduced motion
  switches the springs and movements off and keeps at most a short fade.
- **Reduced motion is used in two cases:** when the device's own setting
  asks for it, and when a person switches it on for a device in our
  settings. A device is not measured; on an old tablet it is switched on
  by hand.
- **Motion never makes a person wait.** An animation does not block
  input: a person can act while it runs.
- **The desktop launcher appears with a very short animation,** of about
  80 ms. It is drawn and takes typing at once; the animation does not
  delay it. See [desktop](../technical/clients/desktop.md).
- **Sounds and vibration are switched on per device.**
- **Whether a toolkit can grow one thing out of another is found out
  while each client is built.**
- **Where a toolkit cannot grow one thing out of another,** a sheet rises
  from below and a page fades in.
- **Only sheets and things that are pressed end with the light
  overshoot.** A page settles without it.

## The motion of the core components

How each core component moves is shown in three films in
[the component library](components/README.md): the controls, the fields
and menus, and the lists and feedback. Each is a page that plays by
itself in a browser, and plays with reduced motion when `?reduced` is
added to its address. They wait for the owner's review.

## Sound and vibration

- **Feedback is visual first.** What happens is shown on the screen, so
  that talking to an assistant feels like a conversation and not like
  operating a machine.
- **There is a small set of sounds of our own.** They are plain tones
  for now, and are replaced later or before the first release.
- **The sounds of a conversation are off unless switched on,** such as
  the tone when an assistant starts to listen. The screen shows those.
- **Every other sound is on unless switched off,** such as a timer or an
  alarm that ends and a notification.
- **The phone can vibrate as part of the feel.** In a conversation this
  is off unless switched on.

## The timings

| Token | Value | Used for |
|---|---|---|
| Instant | 80 ms | The launcher appearing |
| Fast | 140 ms | A press, a hover, a small change of state |
| Base | 240 ms | A toggle, a card, a menu |
| Slow | 420 ms | A sheet, a change of screen, the backdrop changing accent |
| Spring | A light overshoot that settles | Things that appear or are pressed |

In reduced motion every timing is at most a 100 ms fade.

## Open questions

Each proposal below is an agent's and waits for the owner's approval.

- When the code for signing in is wrong, do the six boxes shake once
  sideways, or only turn to the danger outline? The shake is shown in
  [the fields and menus film](components/motion/fields-and-menus.html).
  A text field with an error does not shake. **Proposed, needs
  approval:** Yes, one short shake, and none with reduced motion. A
  wrong code is the one place where a shake is understood at once, and
  it is small and happens once.
- Do the items of a menu arrive together with the menu, or one after
  another? They arrive together in [the fields and menus
  film](components/motion/fields-and-menus.html). **Proposed, needs
  approval:** Together. Motion never makes a person wait, and a menu is
  used at once.
- When another radio is chosen, does the soft ground fade from one row
  to the other, or slide as one ground, the way the chosen part of a
  segmented control does? It fades in [the controls
  film](components/motion/controls.html). **Proposed, needs approval:**
  It fades. The rows of a list stay still; one ground sliding over them
  would draw more attention than a choice needs.
- With reduced motion, does a loader stand still as a ring, or keep
  turning because it shows that something is happening? It stands still
  in [the controls film](components/motion/controls.html). **Proposed,
  needs approval:** It stands still. Reduced motion keeps at most a
  short fade, and a turning ring is movement. The words beside it say
  that something is happening.
- Does a new notification row grow in place at the top of the list, or
  slide in from the top edge? It grows in place in [the lists and
  feedback film](components/motion/lists-and-feedback.html). **Proposed,
  needs approval:** It grows in place. That follows "what opens grows
  from what was touched" as closely as an arrival can, and the rows
  under it stay on screen and slide down.
- When a count changes, does the number pop a little or only change? It
  pops in [the lists and feedback
  film](components/motion/lists-and-feedback.html). **Proposed, needs
  approval:** It only changes, with the short fade. Only sheets and
  things that are pressed end with the overshoot, and a count is
  neither. The film shows the pop, so the film changes when this is
  approved.
- Do the small movements get tokens of their own: the time between
  things that arrive one after another, the distance of a nudge or a
  shake, and the hold before a sheet's content fades in? They are worked
  out from the timing and spacing tokens for now. **Proposed, needs
  approval:** Not yet. They stay worked out from the timing and spacing
  tokens until real screens show which values are needed, as the tokens
  document says of every first value.
