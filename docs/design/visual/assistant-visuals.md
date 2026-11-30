# Assistant visuals

How an assistant appears and reacts to speech. Part of
[the visual design](README.md). What an assistant is, is in
[assistants](../technical/voice/assistants.md).

Status: the first release has three figures, finished as built, with
their face and proportions. No art style is chosen; one can be added
later. The figures can be improved later.

Points marked "(To confirm.)" were answered by an agent at the owner's
request of 29 November 2026. Each is under "To confirm" in
[the open questions](../../open-questions.md) and stands until the owner
corrects it.

## Design

- **Each assistant is a character with its own look,** the same on every
  device that shows it. "Character" is the word for it; "figure" is used
  for its drawn body.
- **A character has its own configuration,** which is its look: a person
  picks a figure and one of its kinds, colours or patterns, and that is
  the whole configuration of its look. An assistant has no colour of its
  own to set. The bee's "own colours" kind keeps the fixed colours it is
  built with. (To confirm.)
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
- **A small view may be framed on the character's face,** with the face
  animated and talking, where the full figure is not on the screen.
  Elsewhere the character is shown as its whole body. The approved
  folded call and list rows still draw the whole figure small; this is
  read as standing until the components thread takes it up.
  (To confirm.)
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
- **The character walks; it never jumps.** When something appears on the
  screen, the character walks to where it is in view again. It does not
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
- **A person can import a character into the system,** such as a model
  made elsewhere. This may come after the first release. The project
  itself cannot ship characters that belong to others.
- **The character is a system of its own.** It is animated and what it
  does follows from what is happening, not from a fixed list of states:
  it may walk about while it talks, tap out a drum roll for a joke, or
  get a light bulb above its head when a notification comes in. Which
  states and behaviours it has is settled in the thread on the
  character. The earlier list of seven states (idle, listening,
  thinking, speaking, muted, waiting and not recognised) is a starting
  point for that thread. How the states, the model's tags and the voice
  are layered is proposed in
  [character control](../technical/voice/character-control.md).
- **Every assistant can have a design of its own.** In the first release
  it is one of the three figures, with the options that figure has, set
  in the assistant's configuration. More designs follow.
- **The project's own characters share one look,** the plain look as
  built, with the family's face and proportions, so that they look like
  one family. An imported character keeps its own look. (To confirm.)
- **The mouth moves when the character talks.** At first it opens with
  the loudness of the voice as it plays, on the device. Mouth shapes from
  the voice's timings come later. See
  [character control](../technical/voice/character-control.md).
  (To confirm.)
- **The first release draws the figures as they are built,** in their
  painted colours with ordinary soft shading. No art style is chosen. An
  art style is an option of the renderer on the same model and clips, and
  can be added later, so nothing is redone when it comes. The
  twenty-three styles on
  [the style board](examples/character-style-board.html) stay as
  candidates. A switch between looks, such as a filter that makes a
  three-dimensional look flat, comes after the first release.
  (To confirm.)
- **The figure is built in the project, in Blender,** from the chosen
  rough picture. An agent builds it through Blender's Python interface,
  starting from the simple parts of the kit, and the owner checks and
  adjusts it. No artist is asked for before the first release. The figures
  can be improved later, by an artist or not. (To confirm.)
- **A person gives their own assistant a look by choosing a figure and
  setting its options:** one of the three figures, with its colours or
  its pattern. Importing a model comes after the first release.
- **Importing a character comes after the first release.** (To confirm.)
- **VRM 1.0 and VRM 0.x files can be imported.** A VRM 0.x file is
  converted to 1.0 on import; many existing models are in that older
  version. Plain glTF and other formats are not imported: without VRM's
  bone names and expressions a figure cannot walk or take the common
  tags. (To confirm.)
- **The figure is a VRM 1.0 model, made in Blender and drawn by our own
  renderer.** It is exported from Blender with the VRM Add-on for
  Blender, and the shared Rust core draws it. This is the second route
  in the table below, and the format in
  [character control](../technical/voice/character-control.md). How it
  is loaded, animated and drawn is in
  [the figure framework](../technical/figure/README.md).
  VRM asks for the bones of a person, which a chibi figure with arms and
  legs has. Parts a person does not have, such as ears, a tail or
  leaves, are extra bones, and their movements are kept as ordinary
  animations in the same file. VRM's own animation files carry only a
  person's bones, the expressions and the gaze; this was checked on the
  exported figures. (To confirm.)
- **A small view is a portrait, apart from the room.** Where the
  character is shown small, such as in a list row or in the header of
  the folded call, it is the same figure framed close, not the figure
  far away in the room. A list row shows a still portrait, made once
  from the figure. Where the small view stands in for the figure, as in
  the folded call, it is drawn live, with its state and its mouth: the
  head view of [the figure framework](../technical/figure/README.md).
  (To confirm.)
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
  replaced. (To confirm.)

## The routes for the first figures

Research found three routes that fit the licence. The second, VRM, is
chosen; see the design above. (To confirm.)

| Route | Gains | Costs |
|---|---|---|
| Drawn parts in layers, moved by our own code in the shared core | No licence risk, the cheapest, anyone can make a figure with free tools | We write the rigging ourselves, and it looks basic |
| A three-dimensional model in the VRM format, drawn by a small renderer of our own in the core | Ready-made expressions and mouth shapes, a free tool to make figures, one file | Graphics work in four clients, more power used on a tablet that is always on, each model's licence must be checked |
| dotLottie animations with their state machines | A free runtime on every platform, one file | The tools to make them are not open, and moving the mouth with speech is clumsy |

Live2D and Spine are ruled out: their licences do not fit GPLv3 and
hardware that is sold. Rive's runtimes fit, but its editor is closed
and paid, so a person could not make their own figure freely.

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

Verified on 29 November 2026:

- The VRM Add-on for Blender is under the MIT or the GPL-3.0 licence, and
  imports and exports VRM Animation files, from its repository and its
  own site.
- The add-on's export offers both VRM 0.0 and VRM 1.0, from a tutorial
  written against its version 2.20.12, not from its own documentation.

Assumed:

- A renderer of our own for a model with blend shapes is a few thousand
  lines, and Slint can show its output. Slint's interface for this is
  marked unstable.
- A VRM 0.x file can be converted to 1.0 by the server on import, without
  Blender. No converter in Rust was checked.
- An agent can build a simple chibi figure through Blender's Python
  interface, with the bones and shape keys VRM needs.

## Open questions

These are for the thread on the character.

- How does the character show that the microphone is muted? The owner
  does not want it to change colour. Ideas: a pose, such as looking
  around, or the figure going darker as if the lights went off.
- How much power does a three-dimensional figure use on an old tablet
  that is on all day? No figures were found. It can only be measured on
  a real tablet, once the figure is built.
- Which of the three figures is the default household assistant: the
  bee, the axolotl or the butterfly?
- An assistant no longer has a colour of its own. Where the interface
  used that colour, what does it use: a colour taken from the figure's
  chosen kind, colour or pattern, or the interface's own accent? The
  places that used it are:
  - [colour](colour.md): the bullet on a character's colour, where the
    figure is drawn in its chosen look and the screen follows the
    person's accent;
  - [identity](identity.md): the candidate "An assistant's colour", where
    the backdrop takes the colour of the assistant that is active;
  - [the assistant colour board](examples/assistant-colour-board.html),
    which shows whose colour a shared screen takes;
  - [the admin mockup](mockups/admin.html), whose page of a character has
    a form with two colours, set with the picker of an accent;
  - the approved page of
    [the accent picker](components/composed/accent-picker.html), with a
    section "Its two colours" for a character;
  - the approved page of
    [the colour wheel](components/composed/colour-wheel.html), whose
    switch "One colour only" was drawn to give a character a single
    colour; whether the switch stays for an accent is open;
  - the approved pages of
    [the character card](components/composed/character-card.html) and
    [the launcher results](components/composed/launcher-results.html),
    which draw the figure in its own two colours;
  - [the tablet](mockups/tablet.html), [phone](mockups/phone.html) and
    [desktop](mockups/desktop.html) mockups, whose notes say the figure
    keeps its own two colours.

  Redrawing these is work for the components thread.
- How are the approved components that draw the character brought in
  line with "never more than one character on a screen" and the face
  view? A card shows an icon, never the character, so the card page
  and the rows of the launcher results that draw the assistant's figure
  are redrawn. The
  folded call's header and the list rows draw the whole figure small: do
  they change to the face view? And does the rule hold in the admin
  panel, whose page of an assistant shows the list of assistants with
  their figures small beside the character card? This is work for the
  components thread.
