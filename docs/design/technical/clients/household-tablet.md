# Household tablet

The Heem app set up as a household device, on a tablet, a phone or a
computer: a device in a room, usually a tablet, in kiosk mode except on a
computer. Part of [the clients design](README.md). The look is in
[the visual design of the tablet](../../visual/tablet.md).

Status: draft. Android and Linux are in the first release. iOS follows
after it.

## What it is

A household device is usually a reasonably modern tablet, at most about
four years old, an iPad or an Android tablet on Android 13 or later, set
up once and left running. An older tablet is not a device the app is
built for. Amazon Fire tablets are not supported. It is a voice device
for everyone in the household, with a screen. It is the same app as the
[phone app](mobile.md), chosen as a household device at set-up. It
announces itself to the server or uses an admin's invite, and waits for
an admin's approval. See [pairing](../server/pairing.md).

A phone and a desktop may be set up as a household device too. Both show
all that a household tablet shows, wallpaper and glance bars included,
and what this file says of the tablet holds for them too, except kiosk
mode on a computer. Only household devices show a wallpaper.

**Texts on a household device name the real device:** "this phone", "this
tablet" or "this computer". The texts quoted in this file are those of a
tablet.

- **Android:** the app can keep listening for the wake word with the
  screen off. The voice service is its own piece in Kotlin over the Rust
  core, apart from the screens, and so is kiosk mode. See
  [phone and tablet app](mobile.md).
- **Kiosk mode on Android** is Android lock task mode, with the app as the
  device owner, set once at set-up (for a test, `adb shell dpm
  set-device-owner`). A tablet whose app is not the device owner falls
  back to screen pinning, which Android asks the person to confirm.
  Android's own unpin gesture then leaves it too.
- **A household phone is in kiosk mode as a tablet is:** pinned, and left
  by a swipe down from the top edge and an admin's emailed code.
- **A household device that an admin removed leaves kiosk mode by itself,**
  as soon as it hears from home that it was removed. Without that it would
  stay pinned with no household screen to leave it from.
- **Leaving kiosk mode is made easy, in two ways.** On the tablet, a swipe
  down from the top edge shows a small sheet "Leave kiosk mode" with an
  admin's sign-in code in six boxes, as at sign-in, with Leave and Cancel.
  The tablet has no sign-in of its own, so an admin confirms with their
  code. Opening the sheet mails nothing: it shows a button "Send code",
  and after it the six boxes. The tablet asks for no email address. The
  server mails a six-digit code, as at sign-in, to every admin of the
  household, and the tablet sends the code in a new message. The server
  answers whether it is a valid code of an admin of this household. Five
  wrong codes block it for a while, as for a pairing code. When the tablet
  cannot leave kiosk mode, it says "The tablet could not leave kiosk mode.
  Try again." The message and its handling are work for the pairing and
  server area. In the admin panel, the device page of the tablet has a
  "Kiosk mode" switch: switched off, the server tells the tablet and it
  leaves kiosk mode; switched on, it is held again. The switch is the
  device setting `kiosk_mode`, which reaches the tablet with the sync like
  its other settings, so a tablet that was offline follows when it is
  back. The app leaves only on what the server sent, not because the page
  asks. An admin who left with a code is not held again by a change of
  another setting, only when the app starts again or the switch is put off
  and on. With the switch off, the swipe from the top edge does nothing.
- **iPad:** the app listens while it is open in the foreground, so it runs
  as a kiosk. The kiosk is Apple's Guided Access, which a person starts and
  ends on the iPad with its own passcode. An app may do that by itself only
  on an iPad that a company manages. So the "Kiosk mode" switch and leaving
  with an admin's code do not exist for an iPad, and a removed iPad stays in
  Guided Access: it shows nothing of the household and says how to end it.
- **A household computer has no kiosk mode: its household screen is full
  screen.** Esc takes it back to a window, and anyone can do that, without
  a code. F11 switches full screen on and off, and the app is full screen
  again each time it starts. Esc closes an open sheet or menu first, and
  leaves full screen only when nothing is open.
- **A household computer has none of the parts of a personal desktop:** no
  launcher and no launcher key, no clipboard history or sync, no capture of
  the desktop's notifications, no tray icon, no personal settings window,
  no push-to-talk keys, and an assistant does not act on its windows.
  Closing its window ends the app. When the set-up ends as a household
  device, the app restarts once, so that none of these run.
- **A household computer listens for the wake word all the time while the
  computer is unlocked,** as a tablet does.
- **While the household screen is full screen, the computer does not blank
  or lock the screen by itself.** Heem asks the desktop for that over D-Bus:
  `org.freedesktop.ScreenSaver` first, then the Inhibit portal. It lets go
  when the screen leaves full screen or the app ends. A lock that a person
  starts by hand still works. On a desktop that offers neither, Heem logs it
  once and goes on.
- **How the app knows** (decision 2187): in the app's own local database
  `signed_in_person.person_id` may be empty, which means that the server
  said this is a household device. A device without a row is not taken for
  one.
- **A browser** is not a fallback in the first release. See
  [voice page](web-voice.md).

Its settings are kept per device, and the admin panel holds those of a
device that has no settings screen of its own, such as whether it listens
for a wake word. See [settings](../server/settings.md).

## The idle screen

While nobody uses it, the tablet shows a wallpaper with three things on
it: a large clock, a few glance bars, and the assistant's figure. A slim
glass shelf runs along the bottom. The bars are in the shelf and the
figure stands on it. Text is sized to be read from across a room, and the
device uses the roomy density.

- **A small screen shows the tablet's layout, mended.** On an upright
  phone the glance bars are stacked under each other in the shelf, with
  the assistants' dots on a row of their own above them. On a phone on its
  side the figure stands on the right, clear of the clock. The tablet's
  layout does not change. See
  [the visual design](../../visual/tablet.md).
- **No hint of the wake word is written on it.** A tablet can have several
  assistants, each with its own wake word.
- **The wallpaper** comes from a gallery that an admin assigns to this
  device or to all household devices. It is shown in full while no
  assistant is active. A wallpaper is only for a household device. When an
  assistant is active, our own backdrop takes its place as the stage. See
  [wallpapers](../server/wallpapers.md).
- **The clock shifts a little now and then,** to protect the screen. This
  is a timer on the client.
- **The glance bars** are small flat cards with one fact each, worth a
  glance: an alarm or a running timer, an urgent item such as an
  approval, or a list chosen for this tablet, such as the shopping list.
  The shelf holds up to three of the most pressing: alarms first, then
  urgent items, then the chosen lists. By default a tablet shows the
  alarm bar and the bar of urgent items. An admin sets for each tablet
  which kinds it shows, their order and the pinned bar, and can pin a bar
  that always shows, for this device, or as a default for all household
  devices. Any recognised household member, not a guest, may also
  change the chosen lists by voice. Only household lists can be chosen.
  A pinned bar takes one of the three places. When there are fewer
  pressing things than places, the last place shows the latest household
  notification that is not settled. See
  [glance bars](../server/glance-bars.md). They show from the device's
  saved copy while home cannot be reached.
- **A touch anywhere on the idle screen shows the areas:** the side bar
  slides in. Nothing is added to the idle screen for it. The idle screen
  comes back after 60 seconds without a touch, when no conversation is
  open. While a sheet holds input that is not saved it does not come back:
  the sheet stays until somebody saves or drops it.
- **Several assistants.** A tablet shows one figure at a time. Only the
  assistants assigned to it appear. Small dots under the figure show that
  there are others. A touch on the dots changes the figure. The assistant
  that was used last is shown first.
- **The figure changes by itself** only if that is switched on, for the
  household or for one device, and then every 10 to 15 minutes. This
  leaves a character free to play an idle animation. See
  [character](../voice/character.md).

## Dark

The tablet follows the light in the room, on one screen. The darker the
room, the darker the same idle screen becomes: the photo is dimmed and the
figure sleeps, and when the room is fully dark everything is black except
the clock. The clock is always shown. It is one screen whose parts change
continuously, not two screens that switch.

A device's settings hold:

- **What drives the darkening:** the light in the room, or hours. A new
  tablet follows the light in the room. A tablet that cannot measure the
  light uses the time of day, with hours that can be set. By the hours
  stays a setting.
- **An Android tablet reads its light sensor** without a permission
  (verified from documentation). Like the iPad's camera meter, it
  calibrates its steps (day, dusk, night, dark) per tablet, not by fixed
  lux values. It keeps the lowest and highest light it measured over the
  last seven days, stored on the device (see the table below), and divides that range into day,
  dusk, night and dark on a logarithmic scale. The seven-day window
  rolls, so the steps are recalculated all the time and follow summer and
  winter time shifts and other changes. Until it has a day of readings it
  follows the hours.
- **The room light table** is `room_light_hourly_readings` in the client's
  device store, with a migration folder of its own. One row is one hour of
  readings: `reading_hour_start_ms` (primary key, the start of the hour in
  milliseconds since the epoch), `lowest_lux` and `highest_lux`. The page
  sends each reading every 30 s (`device_copy.room_light_reading_save`); the
  device updates the lowest and highest of that hour and deletes rows older
  than seven days on each save. The page reads the hours
  (`device_copy.room_light_readings_read`) when it starts, and the save
  answers with them. A row is kept per hour, not per reading, because the
  step needs only the lowest and highest light of the week: that is at most
  169 rows, not 20,000, and it survives a restart.
- **An iPad cannot read its light sensor** (verified from Apple's
  documentation). It may use the camera as a light meter: it takes a
  photo now and then, and is calibrated by photos through the day so it
  knows what bright and dark look like there. It also looks at the time.
  This needs the camera permission and shows the camera indicator while a
  photo is taken.
- **Which of two night screens it uses:** one that goes black except for
  the clock, or one that stops with the figure asleep and never goes fully
  black, such as in a living room.
- **The hours.**
- With "Light and dark" set to "By time", the tablet is light outside the
  hours and at its darkest inside them. With the "Clock" night screen
  everything is black except a dim clock. With "Figure asleep" the photo
  is dimmed, the figure sleeps and the shelf fades, never fully black. The
  change at the start and end of the hours is a smooth fade.
- **The figure sleeps at the night step,** the step before the darkest, and
  not when the room is only a little dark. It holds its asleep pose, with
  its eyes closed, and breathes slowly at 5 frames a second. At the darkest
  step it cannot be seen, and it is not drawn at all. When the screen gets
  lighter it wakes. A figure without an asleep pose stays in its idle pose.
- **On a tablet that is always dark the figure is awake by day.** With
  "Light and dark" set to Dark the screen stays dark, and the figure sleeps
  only when it is night: by the light in the room, or by the night hours
  without a light sensor.
- **A timer or alarm that rings wakes the sleeping figure.** It is awake for
  as long as the ringing bar shows on the shelf, and then sleeps again. The
  screen stays as dim as it was.

In the admin panel, the device page of a household tablet holds, in
Display, "Night screen" (Clock / Figure asleep) and, when "Light and dark"
is "By time", "Dark from" and "Light from". With no hours stored, the
page starts with dark from 21:00 and light from 07:00. In "Cards and figure" it holds
"Conversation closes after" (30 seconds by default, following the
household) and "Pinned areas". The wallpaper gallery is set by the
wallpapers package. See
[the admin panel](../../visual/admin-panel.md).

A person at the tablet may set the night hours too: the tablet's settings
show "Dark from" and "Light from" under the night screen when "Light and
dark" is "By time", as the admin panel does.

This is the light and dark setting of the device, with the same options as
any device. See [the clients](README.md).

**Low-power mode** is that same screen at its darkest: black, at minimum
brightness, with a dim clock, no glass and a still backdrop. It wakes on
voice or touch. A black screen alone saves power only on OLED screens.

## A conversation

When an assistant is active it stands on a stage with the whole figure,
and a column beside it for what was said and any card. The controls are
Mute, Chat, End and the field to type. See
[the clients](README.md).

- **The conversation closes** when the person ends it with End, by a
  spoken end, or by a long silence. Every answer stays on the screen
  until then, with its cards, in both modes (decision 2221). The server
  sends `voice.closed` whenever a conversation closes, and the tablet
  goes back to the idle screen on it; the tablet keeps no time of its
  own. A typed conversation closes two minutes after its last message. A
  call started with a button closes only with End. See
  [summoning](../voice/summoning.md#how-a-conversation-closes).
- **No countdown is shown,** and the character does not wind down.
- **The column is empty until something is said,** with one quiet line.
- **A question to approve that is not answered** stays in Notifications,
  under what needs attention, when its sheet closes with the conversation.
  An approval asked in the conversation runs out once the conversation
  stops: a personal one counts silently as No, a household one is marked
  as expired. An admin approval is never asked on a
  household device. See [approvals](../server/approvals.md).
- **Closing ends the memory.** There is no two-minute memory after a
  close. Guests share one memory while a conversation is open. See
  [assistants](../voice/assistants.md).
- **A recognised person** is named in a chip beside the assistant's name,
  and the accent changes to the person's own until the conversation ends.
  The chip stays when a later voice in the same conversation is refused.
  See [speaker identification](../voice/speaker-identification.md).
- **A wrong match is reported** by a touch on the chip, or by saying that
  the match is wrong. The touch does not offer other people: it only
  reports. The conversation carries on as a guest, and the admins are
  told, with the whole utterance that was matched, the wake word and
  the request, to listen to, unless an
  admin has switched snippets off. See
  [speaker identification](../voice/speaker-identification.md).
- **A voice that is not recognised carries on as a guest,** with a Guest
  chip, only when the assistant is a guest assistant and guests are
  allowed on this device and in the household. Otherwise the assistant
  says that it cannot help. See
  [identity and sharing](../server/identity-and-sharing.md).

## Areas and settings

- **Four pinned areas** are set by an admin, for this device. A tablet
  starts with the assistant, Lists, Timeline and Chat. Nothing on the
  tablet marks them as set by an admin, and there is no pencil to change
  them.
- **The Overview shows household items only.** An item may carry a
  person's name but no personal content, as for every household device.
  See [notifications and
  routing](../server/notifications-and-routing.md#household-devices) and
  [the visual design](../../visual/tablet.md).
- **Of the approvals, the Overview shows only those that anyone in the
  household may answer.** An approval that waits for one person does not
  appear in the tablet's Overview, not even by name. See
  [approvals](../server/approvals.md).
- **Comfort settings can be changed by anyone at the tablet,** without
  signing in: volume, brightness, the size of the chat's text, and how
  dark it gets. They are saved for the device, except the volume and
  brightness of a household computer.
- **On a household computer, Volume and Brightness are the computer's
  own.** The rows show what the computer has now, also when it was changed
  outside Heem. Heem changes them only when somebody does so in Heem: it
  keeps no copy of them, and leaves them as they are when it starts.
  - Volume is that of the sound output in use, such as a headset that was
    just plugged in. A muted output shows as 0%, and is heard again when
    the slider is moved up. When another output takes over during a drag,
    the rest of that drag does nothing, so that a headset never gets the
    volume of the speakers. Without a sound output the slider is off, with
    the line "Heem finds no sound output on this computer."
  - Brightness is that of the computer's built-in screen, while Heem is on
    that screen. At 0% the screen is at its dimmest, not off. On a
    separate monitor the slider is off, with the line "Heem cannot set this
    screen. Use the buttons on the screen." On any other screen Heem cannot
    set, the line is "Heem cannot set the brightness of this screen."
  - This is built for Linux. On Windows and macOS both rows are hidden
    until it is built there.
- **Everything else is for an admin,** and is changed in the admin panel
  only, except the lists on the glance bars, which a recognised
  household member may also change, by voice or in the tablet's
  settings, and the tablet's accent, which an admin changes in the
  tablet's settings (decision 1626). Beyond that, the tablet's own
  settings hold the comfort settings, the row "Accent", the row "For an
  admin" and the dangerous section (see
  [reset and sign out](#reset-and-sign-out)), and nothing else. The tablet
  has no sign-in of its own. A voice match is a convenience, not security.
- **An admin saves the tablet's accent with an emailed code.** The tablet
  sends the change together with a code as for leaving kiosk mode
  (decision 1825), and the server checks it before it saves (decision
  2100).
- **The row "Accent" is always shown,** above the row "For an admin", with
  the current value on the right, such as "Follows the household (Tide)".
  Opening it asks for the admin's code first, unless a confirmation still
  holds. Cancelling the code leaves the settings as they were (decision
  2106).
- **One admin's code covers both the accent and the dangerous section,**
  for 5 minutes, on that connection (decision 2107).
- **An accent that is chosen but not saved is dropped** when the tablet
  goes back to its idle screen (decision 2108).
- **When the confirmation has run out at the moment of saving,** the sheet
  "For an admin" opens over the Accent page and says "An admin has to
  confirm again. Nothing was saved." The choice stays, and is saved once a
  new code is accepted (decision 2109).
- **When home cannot be reached,** a bar across the top says so. See
  [the clients](README.md).

## Reset and sign out

The tablet has both Reset and Sign out, in a dangerous section of its
settings. See [settings](../server/settings.md#reset).

A household phone and a household computer do the same: Reset and Sign
out need an admin's emailed code, and while home cannot be reached anyone
who types the word can reset it.

- **While home can be reached,** a quiet row "For an admin" at the end of the
  settings asks for an admin's emailed code, as for leaving kiosk mode:
  a button "Send code" mails it to every admin of the household. Then the
  dangerous section shows.
- **A tablet can have a code mailed once a minute,** for the row "For an
  admin" and for leaving kiosk mode. A second request within the minute
  sends nothing, and the code already sent stays valid. A used code ends
  the minute, so a new one can be sent at once.
- **The server accepts this tablet's own removal** after that code, for 5
  minutes, on that connection, and for itself only. The code check is the
  one of
  [issue #531](https://github.com/ianwijma/virtual-assistant/issues/531).
  Five wrong codes block the tablet for 10 minutes.
- **While home cannot be reached,** no code can be checked. The section
  shows to everyone with both rows. Sign out is greyed out and says
  "Needs home". Anyone can reset the tablet after typing the word.
- **The Sign out row** says "Removes this tablet from the household."
- **Sign out** needs the admin's code as Reset does, and removes and
  clears the tablet in the same way. A tablet has none of the choices that
  Sign out keeps, so the difference is that Sign out needs home. A
  household computer keeps them as any computer does. See
  [settings](../server/settings.md#reset).
- **A server that answers Reset or Sign out with an error** does not stop
  it: the tablet is cleared all the same, and its record stays until an
  admin removes it.
- **While home can be reached, a refusal because there is no valid admin
  code** is not a server error: the tablet clears nothing and asks for
  the code again, with "An admin has to confirm again. Nothing was
  cleared."
- **When home has not answered a Sign out within 10 seconds** and the
  person presses Keep, the row closes and the sign-out goes on. The closed
  row says "Home has not answered yet. This app signs out when it does."
- **A Reset that home has not answered** says "Home has not answered yet.
  This tablet resets when it does."

## Without the server

The idle screen, the clock and the cached glance bars keep working. An
assistant that is opened says in one line that it cannot reach home. A
timer set on the tablet runs on it and is sent when home is back.

A timer the tablet rang by itself while offline is reported on
reconnect, and the server does not ring it again. See
[timers](../server/timers.md).

## Open questions

None at the moment.
