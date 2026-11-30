# Assistant visuals

How an assistant appears and reacts to speech. Part of
[the visual design](README.md). What an assistant is, is in
[assistants](../technical/voice/assistants.md).

Status: the character is designed in a thread of its own. What is here
is how the rest of the design makes room for it.

## Design

- **Each assistant is a character with its own look,** the same on every
  device that shows it. "Character" is the word for it; "figure" is used
  for its drawn body.
- **A character has its own configuration.** Its colour is set there,
  with what else belongs to its look.
- **A character is an illustrated figure.** Each assistant has its own
  drawn figure, with eyes and a head, so that it can wink, roll its eyes,
  nod and shake its head.
- **The character gets most of the screen** wherever the assistant is the
  subject, as on a household tablet and on the voice page. It stands in
  the middle and the rest of the screen is arranged around it. The
  earlier voice assistant did this, and its arrangement is the reference;
  its look is not reused.
- **On a household tablet the character stands on a stage.** When an
  assistant is active, our own backdrop fills the screen. The whole
  figure stands on the left and can walk across the screen while nothing
  else is shown. A glass column on the right holds what was said and any
  card the assistant shows. This is "Full figure on a stage" on
  [the tablet board](examples/tablet-board.html).
- **The first figures are simple.** They are made to be easy to animate
  from the [reply tags](../technical/voice/reply-tags.md), not to be
  final. A simple three-dimensional figure is the form the owner has in
  mind, if research shows it can be drawn in every client. The figures
  are redesigned in full later.
- **A figure is always shown as its whole body,** never as a head
  alone. A head without a body can upset children. Where a small picture
  of the character is needed, such as in a list row, the whole figure is
  drawn small.
- **A figure can grow over time.** Later it can move across the
  screen. A plain form, such as a sound wave, is possible for an
  assistant without a figure.
- **The figure in the examples and mockups is the figure for now:** a
  simple shape with two eyes, drawn flat with a little depth, that can
  look around. It stays until the figures are designed.
- **The figures are designed in a thread of their own,** not as part of
  this work. Ideas for it: a rendered three-dimensional figure that
  looks around, arms, a gesture for thinking such as a hand at the
  mouth, and a mouth that moves when it talks.
- **On a wider screen the figure gets more of the room.** It is larger
  there than on the stage and call board, and the column beside it is
  narrower.
- **The character is central to the whole experience,** and it is
  designed in a thread of its own. Its questions are kept below for that
  thread and are not answered in this work.
- **The whole screen is the character's canvas.** The character is in
  one space behind and around what a screen shows, like a room.
- **With full motion the character walks; it never jumps.** When
  something appears on the screen, the character walks to where it is in
  view again. It does not disappear in one place and appear in another.
- **With full motion the character becomes smaller by walking away,**
  deeper into the room, and larger by coming closer. That is how it fits
  where it needs to be.
- **Layouts leave room for a larger figure.** A later figure may need
  more space than the one for now, with arms or a whole body, so no
  screen is fitted tightly around the present shape.
- **A character shows expressions.** They are driven by the
  [reply tags](../technical/voice/reply-tags.md): smile, laugh, think,
  surprised, sad, wink, eye roll, nod and shake.
- **The character is a system of its own.** It is animated and what it
  does follows from what is happening, not from a fixed list of states:
  it may walk about while it talks, tap out a drum roll for a joke, or
  get a light bulb above its head when a notification comes in. Which
  states and behaviours it has is settled in the thread on the
  character. The earlier list of seven states (idle, listening,
  thinking, speaking, muted, waiting and not recognised) is a starting
  point for that thread.
- **Three things drive the figure together:** the expression tags in a
  reply, events (what happens, in the conversation or outside it, such
  as a notification or a card), and the character's own behaviour model. See [character](../technical/voice/character.md).
- **The character has a behaviour of its own,** which runs on the device.
  It walks about, looks around and does its own thing. After a long time
  with nothing happening it may sleep for a few minutes and wake again.
  When someone starts to talk to it, it turns, looks at them, may smile,
  and listens.
- **On Linux a simpler figure can be chosen as a setting,** for machines
  where WebGL falls back to drawing in software. See
  [the desktop client](../technical/clients/desktop.md#glass-over-the-desktop).

## The routes for the first figures

Research found three routes that fit the licence. None is chosen.

| Route | Gains | Costs |
|---|---|---|
| Drawn parts in layers, moved by our own code | No licence risk, the cheapest, anyone can make a figure with free tools | We write the rigging ourselves, and it looks basic |
| A three-dimensional model in the VRM format, drawn by a renderer of our own | Ready-made expressions and mouth shapes, a free tool to make figures, one file | Graphics work in the shared web renderer, checked on each engine, more power used on a tablet that is always on, each model's licence must be checked |
| dotLottie animations with their state machines | A free runtime on every platform, one file | The tools to make them are not open, and moving the mouth with speech is clumsy |

Live2D and Spine are ruled out: their licences do not fit GPLv3 and
hardware that is sold. Rive's runtimes fit, but its editor is closed
and paid, so a person could not make their own figure freely.

The figure is drawn by one web renderer shared by every client, and is
checked on each engine: WebKitGTK on Linux, the Android web view and
browsers.

In the web UI, a browser route exists for each: a VRM model is drawn with
three.js and `@pixiv/three-vrm` 3.6 (MIT), layered parts with PixiJS 8
(MIT) or a plain canvas, and dotLottie with `dotlottie-web` (MIT). This
is verified from documentation in
[a JavaScript front end](../../reference/javascript-front-end.md), and
none was built. The route is still not chosen.

## Verified and assumed

Verified on 28 November 2026, from each project's own pages:

- The Rive runtimes, dotlottie-rs and ThorVG are under the MIT licence.
  Filament and SceneView are under Apache 2.0. wgpu and three-vrm are
  under MIT or Apache 2.0.
- Live2D needs a signed release licence, and Spine needs every user of
  the product to hold an editor licence.
- VRM 1.0 has presets for moods, for five mouth shapes, for blinking and
  for where the eyes look.
- About 7% of Android devices have no Vulkan.

Assumed:

- A renderer of our own for a model with blend shapes is a few thousand
  lines.

## Open questions

These are for the thread on the character.

- Where the character is shown small, such as in a list row or in the
  header of the folded call, is that the character far away, or a
  picture of it apart from the room?
- How does the character show that the microphone is muted? The owner
  does not want it to change colour. Ideas: a pose, such as looking
  around, or the figure going darker as if the lights went off.
- With reduced motion, how does the character get from one place to
  another without walking?
- How much power does a three-dimensional figure use on a tablet
  that is on all day? No figures were found.


- In which style are the full figures drawn, when they are redesigned
  later? Five styles are on
  [the figure style board](examples/figure-style-board.html).
- Does a figure have a mouth that moves when it talks, and arms? Both
  are ideas for the thread on the figures.
- Is the figure of the first release a rendered three-dimensional one,
  or the flat one for now?
- Who draws the figures, and how many are there in the first release?
- How does a person give their own assistant a look: by choosing from a
  set of figures, by adjusting parts such as colour and clothing, or by
  supplying their own drawing?
- How playful is the default household assistant: cute, friendly, or
  calm?
- May a person bring their own figure, such as a character they like
  from elsewhere? The project cannot ship characters that belong to
  others.

- From the research: which of the three routes above do the first
  figures take?
