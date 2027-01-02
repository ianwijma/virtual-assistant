# Assistant visuals

How an assistant appears and reacts to speech. Part of
[the visual design](README.md). What an assistant is, is in
[assistants](../technical/voice/assistants.md).

Status: the first release has three figures, finished as built, with
their face and proportions. No art style is chosen; one can be added
later. The figures can be improved later.

## Design

- **Each assistant is a character with its own look,** the same on every
  device that shows it. "Character" is the word for it; "figure" is used
  for its drawn body.
- **A character has its own configuration,** which is its look: a person
  picks a figure and one of its kinds, colours or patterns, and that is
  the whole configuration of its look. An assistant has no colour of its
  own to set. The bee's "own colours" kind keeps the fixed colours it is
  built with. Nothing in the interface takes a colour from the figure or
  the assistant: wherever the interface used an assistant's colour, it
  uses the person's accent.
- **A muted microphone makes the figure go darker,** as if the lights
  went off, and stand still. It does not change colour otherwise. The
  pressed Mute button shows the state too.
- **A character is an illustrated figure.** Each assistant has its own
  drawn figure, with eyes and a head, so that it can wink, roll its eyes,
  nod and shake its head.
- **The character is a cute chibi figure in three dimensions.** It has
  a large head, a small body, arms, legs and a face. A filter that makes
  it look two-dimensional stays possible later.
- **The first release has three figures: a bee, an axolotl and a
  butterfly.** The butterfly has large, beautiful wings. Each is worked
  out in full, so that it supports as many of the AI model's tags and as
  much movement as possible. The three are also what the figure
  framework is developed on: the package, its manifest and the tags in
  [character control](../technical/voice/character-control.md). More
  figures are added later. No art style is chosen; see below.
- **The next figure is a cook for the kitchen,** made with
  [the kit](../technical/figure/figure-format.md#a-kit-to-make-figures-with)
  by an AI agent, in the cosy style of Animal Crossing. The design is our
  own, and looks like no character of that game. The owner chooses its look
  from pictures.
- **The butterfly is the default household assistant.** First-run setup
  creates the default assistant with the butterfly as its figure.
- **Each of the three figures can be configured.**
  - The axolotl's colours can be set. The colour kinds of the axolotl in
    Minecraft are the reference for combinations that work, such as pink,
    brown, gold, cyan and blue.
  - The butterfly has several wing patterns to choose from, each taken
    from a real, colourful butterfly.
  - The bee is set by kind and by one accessory, as built. There are
    seven kinds: own colours, honey bee, bumblebee, red-tailed bumblebee,
    carpenter bee, orchid bee and blue-banded bee. The accessory is none,
    a flower, a crown, a scarf or pollen baskets. No more are added now.
  - The butterfly's wings are about 2.4 head widths across, as built.
  The options are shown on
  [the first figures board](examples/character-first-figures-board.html)
  and can be tried in [the viewer](examples/character-viewer.html).
- **The three figures share one face and one build,** as built. The face
  is the family's: big glossy eyes, a small mouth and a painted blush.
  The build is a large head, a small body and short plump limbs with
  mitten hands. The short arms are accepted; pointing uses a turn or lean
  of the body, the arm and a pointing hand.
- **Its look was chosen from rough pictures first.** A full model is
  built only after the owner is happy with a picture of it. Blender is
  on hand for the model. The first pictures were four boards, the
  exploration for the style, the designs, the faces and the proportions,
  drawn from simple three-dimensional parts by
  [a small kit](examples/chibi-kit.js):
  [styles](examples/character-style-board.html),
  [designs](examples/character-design-board.html),
  [faces](examples/character-face-board.html) and
  [proportions](examples/character-proportion-board.html).
- **The character gets most of the screen** wherever the assistant is the
  subject, as on a household tablet and in the web app. It stands in
  the middle and the rest of the screen is arranged around it. The
  earlier voice assistant did this, and its arrangement is the reference;
  its look is not reused.
- **On a household tablet the character stands on a stage.** When an
  assistant is active, our own backdrop fills the screen. The whole
  figure stands on the left and can walk across the screen while nothing
  else is shown. A glass column on the right holds what was said and any
  card the assistant shows. This is "Full figure on a stage" on
  [the tablet board](examples/tablet-board.html).
- **The first figures are simple and finished as built.** They are made
  to be easy to animate from the
  [reply tags](../technical/voice/reply-tags.md). They can be improved
  later.
- **A small view may be framed on the character's face,** with the face
  animated and talking, where the full figure is not on the screen.
  Elsewhere the character is shown as its whole body. The folded call
  shows the animated face view, not the small whole figure, and cards
  and rows show an icon. The approved pages that still draw the whole
  figure small are redrawn in the components thread.
- **A figure can grow over time.** Later it can move across the
  screen. A plain form, such as a sound wave, is possible for an
  assistant without a figure.
- **The older examples and mockups still draw an earlier figure:** a
  simple flat shape with two eyes. The three figures replace it when
  those pages are redrawn.
- **On a wider screen the figure gets more of the room.** It is larger
  there than on the stage and call board, and the column beside it is
  narrower.
- **The character is central to the whole experience,** and it is
  designed in a thread of its own.
- **The whole screen is the character's canvas.** The character is in
  one space behind and around what a screen shows, like a room.
- **The character walks; it never jumps.** When a sheet or a change of
  layout leaves it out of view, it walks to where it is in view again. A
  card leaves it standing still and never covers its head. It does not
  disappear in one place and appear in another. Reduced motion is the
  one exception; see below.
- **The character becomes smaller by walking away,** deeper into the
  room, and larger by coming closer. That is how it fits where it needs
  to be.
- **Layouts leave room for a larger figure.** A later figure may need
  more space than the one for now, with arms or a whole body, so no
  screen is fitted tightly around the present shape.
- **A character shows expressions.** The AI model drives them through
  the [reply tags](../technical/voice/reply-tags.md). The first list is
  smile, laugh, think, surprised, sad, wink, eye roll, nod and shake.
- **Not every character has the same tags.** A figure declares which
  tags it has and what each one does, and the AI model is told this, so
  that it can choose well which tag to use, where and when. How this
  works is in
  [character control](../technical/voice/character-control.md).
- **A household can add characters of its own,** made with an AI agent or
  by hand, as one file with the model, its animations and the list of what
  it can do. See
  [custom figures](../technical/figure/custom-figures.md). The project
  itself cannot ship characters that belong to others.
- **The character is a system of its own.** It is animated and what it
  does follows from what is happening, not from a fixed list of states:
  it may walk about while it talks, tap out a drum roll for a joke, or
  get a light bulb above its head when a notification comes in. Which
  states and behaviours it has is settled in the thread on the
  character. The earlier list of seven states (idle, listening,
  thinking, speaking, muted, waiting and not recognised) is a starting
  point for that thread. How the states, the model's tags and the voice
  are layered is set out in
  [character control](../technical/voice/character-control.md).
- **Every assistant can have a design of its own.** In the first release
  it is one of the three figures, with the options that figure has, set
  in the assistant's configuration. More designs follow.
- **The project's own characters share one look,** the plain look as
  built, with the family's face and proportions, so that they look like
  one family. An imported character keeps its own look.
- **The mouth moves when the character talks.** At first it opens with
  the loudness of the voice as it plays, on the device. Mouth shapes from
  the voice's timings come later. See
  [character control](../technical/voice/character-control.md).
- **The first release draws the figures as they are built,** in their
  painted colours with ordinary soft shading. No art style is chosen. An
  art style is a material and a pass over the picture, on the same model
  and clips, and can be added later, so nothing is redone when it comes.
  The
  twenty-three styles on
  [the style board](examples/character-style-board.html) stay as
  candidates. A switch between looks, such as a filter that makes a
  three-dimensional look flat, comes after the first release.
- **The figure is built in the project, in Blender,** from the chosen
  rough picture. An agent builds it through Blender's Python interface,
  starting from the simple parts of the kit, and the owner checks and
  adjusts it. No artist is asked for before the first release. The figures
  can be improved later, by an artist or not.
- **A person gives their own assistant a look by choosing a figure and
  setting its options:** one of the three figures or one the household
  added, with its colours or its pattern.
- **The model of an added character is VRM 1.0.** The older VRM 0.x comes
  later. Plain glTF and other formats are not taken: without VRM's bone
  names and expressions a figure cannot walk or take the common tags.
- **The figure is a VRM 1.0 model, made in Blender, and drawn with
  three.js and `@pixiv/three-vrm`** on a canvas in the shared web UI, on
  every client. It is exported from Blender with the VRM Add-on for
  Blender. The Rust core decides its pose and behaviour, so it acts the
  same everywhere. This is the second route in the table below, and the
  format in
  [character control](../technical/voice/character-control.md). How it
  is loaded, animated and drawn is in
  [the figure framework](../technical/figure/README.md).
  VRM asks for the bones of a person, which a chibi figure with arms and
  legs has. Parts a person does not have, such as ears, a tail or
  leaves, are extra bones, and their movements are kept as ordinary
  animations in the same file. VRM's own animation files carry only a
  person's bones, the expressions and the gaze; this was checked on the
  exported figures.
- **A small view is a portrait, apart from the room.** Where the
  character is shown small, such as in the header of the folded call, it
  is the same figure framed close, not the figure far away in the room.
  Where the small view stands in for the figure, as in the folded call,
  it is drawn live, with its state and its mouth: the head view of
  [the figure framework](../technical/figure/README.md). A card or a row
  shows an icon, not a portrait.
- **There is never more than one character on a screen.** While the
  character is on the screen nothing else shows it: no card, row or
  notification draws a second one, and the character on the screen
  reacts instead, also to a notification. Only when it is not visible,
  for example when a chat covers it, a small view framed on its face is
  shown, with its face animated and its mouth moving. No character is
  drawn inside an A2UI screen, and a card shows an icon. See
  [A2UI](../technical/a2ui.md).
- **With reduced motion the character fades to its new place.** It fades
  out where it stands and in where it needs to be, each fade at most
  100 ms, as in [motion](motion.md). It does not walk. Its face still
  changes, blinks and speaks; only movement across the screen is
  replaced.
- **Three things drive the figure together:** the expression tags in a
  reply, events (what happens, in the conversation or outside it, such
  as a notification or a card), and the character's own behaviour model. See [character](../technical/voice/character.md).
- **The character has a behaviour of its own,** which runs on the device.
  It walks about, looks around and does its own thing. After a long time
  with nothing happening it may sleep for a few minutes and wake again.
  When someone starts to talk to it, it turns, looks at them, may smile,
  and listens.
- **The same figure is drawn on every machine.** There is no simpler
  figure and no setting for one. See
  [rendering](../technical/figure/rendering.md#when-it-cannot-be-drawn).

## The routes for the first figures

Research found three routes that fit the licence. The second, VRM, is
chosen; see the design above.

| Route | Gains | Costs |
|---|---|---|
| Drawn parts in layers, moved by our own code | No licence risk, the cheapest, anyone can make a figure with free tools | We write the rigging ourselves, and it looks basic |
| A three-dimensional model in the VRM format | Ready-made expressions and mouth shapes, a free tool to make figures, one file, and a mature library to draw it in a web page | Checked on each web engine, more power used on a tablet that is always on, each model's licence must be checked |
| dotLottie animations with their state machines | A free runtime on every platform, one file | The tools to make them are not open, and moving the mouth with speech is clumsy |

Live2D and Spine are ruled out: their licences do not fit GPLv3 and
hardware that is sold. Rive's runtimes fit, but its editor is closed
and paid, so a person could not make their own figure freely.

The figure is drawn in the one web UI shared by every client, with
three.js and `@pixiv/three-vrm`, and is checked on each engine: WebKitGTK
on Linux, the Android web view and browsers. The other two routes have a
browser library too, PixiJS 8 (MIT) or a plain canvas for layered parts,
and `dotlottie-web` (MIT) for dotLottie. This is verified from
documentation in
[a JavaScript front end](../../reference/javascript-front-end.md).

## Verified and assumed

Verified on 28 November 2026, from each project's own pages:

- The Rive runtimes, dotlottie-rs and ThorVG are under the MIT licence.
  three-vrm is under MIT.
- Live2D needs a signed release licence, and Spine needs every user of
  the product to hold an editor licence.
- VRM 1.0 has presets for moods, for five mouth shapes, for blinking and
  for where the eyes look.

Verified on 29 November 2026:

- The VRM Add-on for Blender is under the MIT or the GPL-3.0 licence, and
  imports and exports VRM Animation files, from its repository and its
  own site.
- The add-on's export offers both VRM 0.0 and VRM 1.0, from a tutorial
  written against its version 2.20.12, not from its own documentation.

Assumed:

- three.js and three-vrm draw a figure within the budget in the web view
  of each client. See
  [the desktop client](../technical/clients/desktop.md#verified-and-assumed).
- An agent can build a simple chibi figure through Blender's Python
  interface, with the bones and shape keys VRM needs.

## Open questions

None at the moment. A reading, on who gets the cook, is under "To confirm" in
[the open questions](../../open-questions.md#your-own-assistant-figures-and-voices).
