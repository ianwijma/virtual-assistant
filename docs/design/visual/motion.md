# Motion and sound

How things move, and what is heard and felt. Part of
[the visual design](README.md).

Status: agreed. What the web engine of each platform can do is found out during the build.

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
  A loader is the exception: it keeps turning, since it shows that the
  app has not stopped.
- **Reduced motion is used in two cases:** when the device's own setting
  asks for it, and when a person switches it on for a device in our
  settings. A device is not measured; on a slow device it is switched on
  by hand.
- **Motion never makes a person wait.** An animation does not block
  input: a person can act while it runs.
- **The desktop launcher appears with a very short animation,** of about
  80 ms. It is drawn and takes typing at once; the animation does not
  delay it. See [desktop](../technical/clients/desktop.md).
- **Sounds and vibration are switched on or off per device.** What is on
  at first is under [sound and vibration](#sound-and-vibration).
- **Whether the web engine of a platform can grow one thing out of
  another is found out while each client is built.** In WebKitGTK our
  demos do it with `clip-path` and `@property`.
- **Where the engine cannot grow one thing out of another,** a sheet rises
  from below and a page fades in.
- **Sheets, things that are pressed and small marks that appear or
  change end with the light overshoot.** A dot that arrives and a count
  that changes pop a little. A page settles without it.
- **A wrong sign-in code shakes its boxes once,** a short way. Nothing
  else shakes: a field with an error only turns to the danger colour.
- **What is chosen from a group moves to its new place as one thing.**
  The lifted part of a segmented control and the soft ground of a radio
  slide to what is chosen, with the light overshoot.
- **A new row grows in place.** A new notification grows from its top
  edge at the top of its list, and the rows under it slide down.
- **A menu unfolds out of its control.** It starts as the size and
  place of the field or button that opened it and opens out to its full
  size, with the light overshoot, and its items fade in together as it
  opens. It folds back into the control more quickly. Where the engine
  cannot do this, the menu grows from the edge of its control. This is
  "C" in [the menu opening film](components/motion/menu-opening.html).
- **A part that grows in a state moves nothing around it.** The room for
  its largest state is always kept. What is meant to grow with its
  content, such as a text field, may push what is below it.
- **The line under the open area of the tab bar stretches to the newly
  opened area.** Its head leaves first and travels for Base (240 ms) with
  the standard easing, passing the new place by 4 (one step of the
  spacing scale, s-1); its tail starts after Fast (140 ms), travels for
  Base with the same easing and catches up, and the line settles at its
  own width with the light overshoot. With reduced motion the line does
  not travel: it fades out and in again at its new place. This is "B" of
  [the film](components/motion/tab-bar-line.html).
- **The notification stack opens and folds as in the film.** The deck of
  cards fans out into the long list and folds back; see
  [the film](components/motion/notification-stack.html).
- **The small movements have no tokens of their own yet.** The time
  between things that arrive one after another, and the distance of a
  nudge or a shake, are worked out from the timing and spacing tokens
  until real screens show which values are needed.

## The motion of the core components

How each core component moves is shown in three films in
[the component library](components/README.md): the controls, the fields
and menus, and the lists and feedback. A fourth shows the four ways of
opening a menu that were chosen from. Each is a page that plays by
itself in a browser, and plays with reduced motion when `?reduced` is
added to its address. The owner has approved them.

## Sound and vibration

- **Feedback is visual first.** What happens is shown on the screen, so
  that talking to an assistant feels like a conversation and not like
  operating a machine.
- **There is a small set of sounds of our own.** They are plain tones
  for now, and are replaced later or before the first release. The
  first set is three: a notification, an alarm that also serves a timer
  and is repeated while it rings, and the tone when an assistant starts
  to listen. They are
  under CC BY-SA 4.0. See
  [licensing](../technical/licensing-and-hardware.md#bundled-assets).
- **The sounds of a conversation are off unless switched on,** such as
  the tone when an assistant starts to listen. The screen shows those.
- **Every other sound is on unless switched off,** such as a
  notification. An alarm or a timer that a person set always rings.
- **The listening tone plays once, when a conversation starts.** It does
  not play again each time the assistant listens after an answer.
- **On the desktop the notification sound goes with the card.** Of
  several notifications that arrive at once, one sound is heard: a
  notification that arrives while the sound plays does not start it
  again. A card and its sound come as long as the app runs, also when its
  main window is closed or the computer is locked. See
  [desktop](../technical/clients/desktop.md#notifications).
- **A clipboard item sent to the desktop has the notification sound.** It
  has a switch of its own, on at first. It is one of the other sounds, so
  it is off too when those are off.
- **On the desktop the alarm repeats every 1.5 seconds until the ring
  ends,** and for 5 minutes at most when nobody stops it. Several timers
  that ring make one sound.
- **On the phone Android plays our sound with the notification,** so the
  phone's volume and Do Not Disturb keep working. Every new notification
  that is not silent plays it, also while an earlier one is still in the
  shade. For this the app has a group of its own, so that Android 16 does
  not mute the later one (decision 2008).
- **On the phone the alarm repeats on Android's alarm volume,** every 1.5
  seconds and for 5 minutes at most, also on silent and on vibrate. See
  [phone and tablet app](../technical/clients/mobile.md#a-ringing-alarm-or-timer).
- **The phone can vibrate as part of the feel.** This is off unless
  switched on. It vibrates when a notification arrives that is not
  silent, and when an assistant starts to listen.
- **Vibration has three values:** on, off in a conversation, and off.
  With "Off in a conversation" the phone vibrates only for a
  notification that arrives outside a conversation. The phone's settings
  show it as one row that opens a menu with the three.
- **The package "Sounds and vibration" of stage 5 builds this**
  (decision 1624): it plays the notification sound and the listening
  tone, makes the phone vibrate, and builds the switches for sounds on
  each device and the row for vibration on the phone only. How a
  ringing timer reaches the person on the desktop is in [desktop](../technical/clients/desktop.md#notifications).

## The timings

| Token | Value | Used for |
|---|---|---|
| Instant | 80 ms | The launcher appearing |
| Fast | 140 ms | A press, a hover, a small change of state |
| Base | 240 ms | A toggle, a card, a menu |
| Slow | 420 ms | A sheet, a change of screen, the backdrop changing accent |
| Wait (`t-wait`) | 500 ms | The delay before the thin wait line shows |
| Spring | A light overshoot that settles | Things that appear or are pressed |

In reduced motion every timing is at most a 100 ms fade.

## Open questions

None at the moment.
