# Character

The look and behaviour of an assistant, as a system of its own. Part of
[the voice design](README.md). How it looks is in
[the visual design](../../visual/assistant-visuals.md).

Status: draft. The character is designed in a thread of its own. This
file holds what is decided for the technical side, and the questions
that thread will not answer.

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
| Two colours | The colours the figure is drawn in. They may be the same colour |

- **The colours are set with the accent picker,** by whoever may change
  the assistant. See [colour](../../visual/colour.md).
- **The figure is drawn in its own colours** everywhere, whoever it talks
  to. The backdrop and the buttons follow the accent, not the character.
  Nothing is done when the two are alike.
- **An assistant without a figure shows a sound wave,** driven by the
  level of the sound. It has no expressions, so character tags are not
  offered to the model for it. See [reply tags](reply-tags.md).
- **A figure can grow.** It can begin as a head and become a whole
  figure that moves across the screen. The configuration must therefore
  not fix the figure to one size or one form.

## Which technique draws the figure

This is not chosen. Three routes fit the licence: drawn parts in layers
moved by our own code, a three-dimensional model in
the VRM format drawn by a renderer of our own, and dotLottie animations.
Live2D and Spine are ruled out, because their licences do not fit GPLv3
and hardware that is sold. The routes are compared in
[assistant visuals](../../visual/assistant-visuals.md), where the choice
is a question for the thread on the character.

The server sends what is happening, and the device draws it. The server
does not send positions or frames.

- **The server stores a character's assets with the assistant.** A
  device fetches them and keeps a copy, so it draws the character while
  home cannot be reached. The size limit of a figure is set once the
  route for the figures is known.

## What drives the character

The character is not a fixed list of states. What it does follows from
what happens. It may walk about while it talks, or show a light bulb
when a notification comes in. It is driven by a mixture of three things:
the tags of the model, events, and a behaviour model of its own that runs
on the device. These are its inputs.

| Input | Comes from |
|---|---|
| The state of the device: idle, listening, thinking, speaking, follow-up, refusing, ringing | The server, as in [summoning](summoning.md). It is sent as "the device's new state", with a few flags: muted, winding down and a notification arrived |
| Muted | The person, with the Mute button. The character looks muted. The device mutes and tells the server, which holds it as a state of the conversation. See [assistants](assistants.md) |
| Winding down | The server, ahead of a conversation closing. See [summoning](summoning.md) |
| An expression, such as a smile or an eye roll | A [reply tag](reply-tags.md), at the time its timing rules give |
| The recognised person | The server. See [speaker identification](speaker-identification.md) |
| The level of the sound | The device, which measures what it plays and what its microphone hears. This costs no traffic and stays in step with what is heard |
| A card or a screen is shown | The client itself: it tells its own figure |

- **The character has a behaviour of its own.** The behaviour model runs
  on the device. The character walks about, looks around and does its own
  thing. After a long time with nothing happening, such as half an hour,
  it may sleep for a few minutes and wake again. When someone starts to
  talk to it, it turns, looks at them, may smile, and listens.
- **The character walks into view and never jumps,** with full motion.
  How it gets from one place to another with reduced motion is an open
  question in [assistant visuals](../../visual/assistant-visuals.md).
  When something appears on the screen, the character walks to where it is in view
  again. The client moves it from the changes of state; the server does
  not send positions.
- **The whole screen is its room.** The character is in one space behind
  and around what a screen shows. It gets smaller by walking away, deeper
  into the room, with full motion.
- **It stands still when a card appears,** and a card never covers its
  head. The client holds this, since only it knows what is on screen.
- **Where the assistant is not the subject** the whole figure is drawn
  small, never a head alone. Where this is shown is in the visual
  design.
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
  thousand lines.
- That the simple figure can be driven by the nine expression tags and
  the state of the device alone.

## Open questions

None at the moment.
