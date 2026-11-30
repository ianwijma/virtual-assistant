# Character

The look and behaviour of an assistant, as a system of its own. Part of
[the voice design](README.md). How it looks is in
[the visual design](../../visual/assistant-visuals.md).

Status: draft. The character is designed in a thread of its own. This
file holds what is decided for the technical side. How the character is
controlled, as a proposal of that thread, is in
[character control](character-control.md): the figure's manifest, the
tags, their timing and the renderer. How a figure is loaded, animated
and drawn is in [the figure framework](../figure/README.md).

Points marked "(To confirm.)" stand as written until the owner corrects
them. Each is under "To confirm" in
[the open questions](../../../open-questions.md).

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
  Nothing is done when the two are alike. What the interface uses where
  it used an assistant's colour is an open question in
  [assistant visuals](../../visual/assistant-visuals.md).
- **An assistant without a figure shows a sound wave,** driven by the
  level of the sound. It has no expressions, so character tags are not
  offered to the model for it. See [reply tags](reply-tags.md).
- **A figure can grow.** It can begin as a head and become a whole
  figure that moves across the screen. The configuration must therefore
  not fix the figure to one size or one form.

## How the figure is drawn

The figure is a three-dimensional model in the VRM 1.0 format, made in
Blender and drawn by our own renderer in the shared Rust core, through
wgpu. (To confirm.) The other routes that fit the licence, drawn parts in
layers and dotLottie animations, are compared in
[assistant visuals](../../visual/assistant-visuals.md). Live2D and Spine
are ruled out, because their licences do not fit GPLv3 and hardware that
is sold. The format and the renderer are proposed in
[character control](character-control.md) and
[the figure framework](../figure/README.md).

The server sends what is happening, and the device draws it. The server
does not send positions or frames.

- **The server stores a character's assets with the assistant.** A
  device fetches them and keeps a copy, so it draws the character while
  home cannot be reached. The size limit of a figure is set with the
  figure framework's budget, once the route above is confirmed.

## What drives the character

The character is not a fixed list of states. What it does follows from
what happens. It may walk about while it talks, or show a light bulb
when a notification comes in. These are its inputs.

| Input | Comes from |
|---|---|
| The state of the device: idle, listening, thinking, speaking, follow-up, refusing, ringing | The server, as in [summoning](summoning.md). It is sent as "the device's new state", with a few flags: muted, winding down and a notification arrived |
| Muted | The person, with the Mute button. The character looks muted. The device mutes and tells the server, which holds it as a state of the conversation. See [assistants](assistants.md) |
| Winding down | The server, ahead of a conversation closing. See [summoning](summoning.md) |
| An expression, such as a smile or an eye roll | A [reply tag](reply-tags.md), sent as a tag event with the clause it stands in and its time within that clause. The device fires it by its own clock as the clause plays. In the first release the time is estimated from the tag's place in the text. (To confirm.) |
| The recognised person | The server. See [speaker identification](speaker-identification.md) |
| The level of the sound | The device, which measures what it plays and what its microphone hears. This costs no traffic and stays in step with what is heard |
| A card or a screen is shown | The client itself: it tells its own figure |

- **The character walks into view and never jumps.** When something
  appears on the screen, the character walks to where it is in view
  again. The client moves it from the changes of state; the server does
  not send positions.
- **The whole screen is its room.** The character is in one space behind
  and around what a screen shows. It gets smaller by walking away, deeper
  into the room.
- **It stands still when a card appears,** and a card never covers its
  head. The client holds this, since only it knows what is on screen.
  The figure framework proposes otherwise; see the open questions.
- **There is never more than one character on a screen.** While the
  character is on the screen nothing else shows it: no card, row or
  notification draws a second one, and the character on the screen
  reacts instead, also to a notification. The A2UI catalog has no
  Character component. See [A2UI](../a2ui.md).
- **Where the full figure is not on the screen,** for example when a
  chat covers it or the assistant is not the subject, a small view
  framed on the character's face is shown, with the face animated and
  talking. It is drawn by the client, outside any card. (To confirm.)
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

Assumed, needing a build to confirm:

- That a renderer of our own for a model with blend shapes is a few
  thousand lines, and that Slint can show its output. Slint's interface
  for this is marked unstable.
- That a figure can be driven by its own tags, the state of the device
  and its flags, and the layout of the screen alone. See
  [the figure framework](../figure/README.md).

## Open questions

- When a card appears where the character stands, does the character
  stand still with the card placed so that it never covers its head, as
  this file says, or walk to a free place, as the figure framework's
  behaviour layer proposes in [animation](../figure/animation.md)?
  Suggested answer: the character stands still, and the card is placed
  so that it never covers the character's head, as decisions 357 and 358
  say. The character walks only when something other than a card, such
  as a sheet or a change of layout, leaves it out of view. The figure
  framework's proposal is changed to match.
