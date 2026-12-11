# Character

The look and behaviour of an assistant, as a system of its own. Part of
[the voice design](README.md). How it looks is in
[the visual design](../../visual/assistant-visuals.md).

Status: agreed by the owner, not built yet. This
file holds what is decided for the technical side. How the character is
controlled is in
[character control](character-control.md): the figure's manifest, the
tags, their timing and how it is drawn. How a figure is loaded, animated
and drawn is in [the figure framework](../figure/README.md).

## Words

- **Character** is an assistant's look and behaviour.
- **Figure** is its drawn body.

Names in data and code follow these two words.

## The configuration of a character

Every [assistant](assistants.md) has a character, and the character has
a configuration of its own, kept on the server with the assistant. It is
the same on every device that shows it.

| Part | What it holds |
|---|---|
| Figure | The drawn figure and its assets. An assistant may have none |
| The figure's option | The kind, colour or pattern chosen from those the figure offers, such as the bee's kind and accessory |

- **A character has no colours to set.** Whoever may change the
  assistant picks a figure and its kind, colour or pattern, and that is
  the whole configuration of its look. The accent picker and the
  colour wheel set accents, a person's own among them, not a character.
  See [colour](../../visual/colour.md).
- **The figure is drawn in its chosen look** everywhere, whoever it talks
  to. The backdrop and the buttons follow the accent, not the character.
  Nothing is done when the two are alike. Nothing in the interface takes
  a colour from the figure or the assistant; wherever the interface
  used an assistant's colour, it uses the person's accent. See
  [assistant visuals](../../visual/assistant-visuals.md).
- **An assistant without a figure shows a sound wave,** driven by the
  level of the sound. It has no expressions, so character tags are not
  offered to the model for it. See [reply tags](reply-tags.md).
- **A figure can grow.** It can begin as a head and become a whole
  figure that moves across the screen. The configuration must therefore
  not fix the figure to one size or one form.

## How the figure is drawn

The figure is a three-dimensional model in the VRM 1.0 format, made in
Blender. It is drawn with three.js and `@pixiv/three-vrm` on a canvas in
the shared web UI, on every client. The Rust core decides the pose and
the behaviour, so the character acts the same everywhere. The other
routes that fit the licence, drawn parts in layers and dotLottie
animations, were compared in
[assistant visuals](../../visual/assistant-visuals.md). Live2D and Spine
are ruled out, because their licences do not fit GPLv3 and hardware that
is sold. The format and the drawing are set out in
[character control](character-control.md) and
[the figure framework](../figure/README.md).

The server sends what is happening, and the device draws it. The server
does not send positions or frames.

- **The server stores a character's assets with the assistant.** A
  device fetches them and keeps a copy, so it draws the character while
  home cannot be reached. A figure package is at most 50 MB. See
  [figure data](../figure/figure-data.md).

## What drives the character

The character is not a fixed list of states. What it does follows from
what happens. It may walk about while it talks, or show a light bulb
when a notification comes in. It is driven by a mixture of three things:
the tags of the model, events, and a behaviour model of its own that runs
on the device. These are its inputs.

| Input | Comes from |
|---|---|
| The state of the device: idle, listening, thinking, speaking, follow-up, refusing, ringing | The server, as in [summoning](summoning.md). It is sent as "the device's new state", with a few flags: muted, winding down and a notification arrived |
| Muted | The person, with the Mute button. The character looks muted: it goes darker, as if the lights went off, and stands still. It does not change colour otherwise. The device mutes and tells the server, which holds it as a state of the conversation. See [assistants](assistants.md) |
| Winding down | The server, ahead of a conversation closing. See [summoning](summoning.md) |
| An expression, such as a smile or an eye roll | A [reply tag](reply-tags.md), sent as a tag event with the clause it stands in and its time within that clause. The device fires it by its own clock as the clause plays. The speech is never cut for a tag; the time comes from the voice's own timings, or from an estimate of the tag's place in the text when the voice gives none or the timings fail |
| The recognised person | The server. See [speaker identification](speaker-identification.md) |
| The level of the sound | The device, which measures what it plays and what its microphone hears. This costs no traffic and stays in step with what is heard |
| A card or a screen is shown | The client itself: it tells its own figure |

If the reading on removing the close time and the memory stands (open questions, To confirm), the winding-down state falls away.

- **The character has a behaviour of its own.** The behaviour model runs
  on the device. The character walks about, looks around and does its own
  thing. After a long time with nothing happening, such as half an hour,
  it may sleep for a few minutes and wake again. When someone starts to
  talk to it, it turns, looks at them, may smile, and listens. See
  [figure animation](../figure/animation.md).
- **The character walks into view and never jumps.** When a sheet
  or a change of layout leaves it out of view, it walks to where it is in
  view again. With reduced motion it fades to its new place instead of
  walking. The client moves it from the changes of state; the server does
  not send positions.
- **The whole screen is its room.** The character is in one space behind
  and around what a screen shows. It gets smaller by walking away, deeper
  into the room, with full motion.
- **It stands still when a card appears,** and a card never covers its
  head. The client holds this, since only it knows what is on screen.
  The character walks only when something other than a card, such as a
  sheet or a change of layout, leaves it out of view.
- **There is never more than one character on a screen.** While the
  character is on the screen nothing else shows it: no card, row or
  notification draws a second one, and the character on the screen
  reacts instead, also to a notification. The A2UI catalog has no
  Character component. See [A2UI](../a2ui.md).
- **Where the full figure is not on the screen,** for example when a
  chat covers it or the assistant is not the subject, a small view
  framed on the character's face is shown, with the face animated and
  talking. It is drawn by the client, outside any card.
  Where this is shown is in the visual design.
- **The backdrop reacts too.** Our own backdrop has a movement for each
  state of the assistant and reacts to the sound of the voice. It is
  still with reduced motion and in low-power mode, so the client reads
  both settings. See [glass](../../visual/glass.md).
- **Events are added only when a behaviour needs them.** Until then the
  server sends the state of the device and the flags above, and nothing
  more.
- **A device that does not show a character** is not offered character
  tags. Showing a character is a capability of the device. See
  [protocol](../server/protocol.md).

## Verified and assumed

Verified in the visual design's research, on 28 November 2026:

- The licences of the runtimes named above, and that Live2D and Spine
  do not fit.

Verified from documentation in
[the research into a JavaScript front end](../../../reference/javascript-front-end.md),
on 29 November 2026:

- `@pixiv/three-vrm` 3.6 is under the MIT licence and is mature.

Assumed, needing a build to confirm:

- That three.js, which three-vrm builds on, is under the MIT licence as
  well. It is checked when it is added.
- That three.js and three-vrm draw a figure within the budget in the web
  view of each client. The first build task tries it. See
  [desktop](../clients/desktop.md).
- That a figure can be driven by its own tags, the state of the device
  and its flags, the behaviour model and the layout of the screen alone.
  See [the figure framework](../figure/README.md).

## Open questions

None at the moment.
