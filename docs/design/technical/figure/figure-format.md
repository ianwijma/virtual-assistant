# The figure file format

What is in the file of a figure, so that a person or an AI agent can make
one without knowing our code. Part of [the figure framework](README.md).
How a figure is added to a household is in
[custom figures](custom-figures.md). Where another document says something
else about the file, this one counts.

Status: agreed by the owner on 2 January 2027. The package and the manifest
it builds on are in use for the three figures that come with Heem; what is
new is not built yet. See [figure data](figure-data.md) and
[character control](../voice/character-control.md).

## One file, more than a model

**A figure file says what the figure looks like and what it can do.** It is
an ordinary zip file with the ending `.vfigure`:

```text
ember.vfigure
  figure.toml          what the figure is and what it can do (required)
  ember.vrm            the 3D model, VRM 1.0 (required)
  clips/*.vrma         the animations, VRM Animation 1.0 (at least one)
  textures/*.png       the textures of each look
  previews/*.webp      the still pictures
  LICENCE              the terms
```

**The list of what it can do is in `figure.toml`.** Each entry is a tag:
its name, two texts for the AI model, and what plays.

```text
the AI model writes       figure.toml says               the device plays
"Hello! [[wave]]"   ──▶   wave: clips/wave.vrma,   ──▶   the clip and the
                          with the smile                 smile, at that word
```

1. The server puts the tags of the figure in the instructions of the AI
   model, with what each does and when to use it.
2. The model writes a tag in its answer, where the action belongs.
3. The device looks the tag up in the figure's own list and plays what it
   names, at that moment in the speech.

So a tag with a new name needs no change in our code. This works today for
the three figures that come with Heem.

## `figure.toml`

### What the figure is

| Field | Required | What it holds |
|---|---|---|
| `format` | Yes | The version of this format, a whole number. Now 1 |
| `id` | Yes | A short name of the author's choice, such as `ember-fox`: lower-case letters, digits and hyphens |
| `name` | Yes | The name people see, such as "Ember the fox" |
| `version` | Yes | The figure's own version, such as `1.0.0` |
| `model` | Yes | The model file |
| `author` | Yes | Who made it. New |
| `licence` | Yes | The terms, as an SPDX name or "own use". Read by the server from now on |
| `description` | No | One line for the admin panel. New |
| `source` | No | The address it came from. New |
| `preview` | No | The still picture of the whole figure. New. Without it the admin panel makes one when the figure is added |
| `parts` | No | What a person's body lacks or may lack: `arms`, `legs`, `wings`, `tail` and so on |
| `requires` | No | Names of features a device must know to show the figure as meant. New. An older app then says so, in place of leaving a movement out without a word |

### What it can do: the tags

```toml
[[tag]]
name = "wave"                 # what the AI model writes: [[wave]]
does = "Waves one paw"        # told to the AI model
when = "Greeting someone or saying goodbye"   # told to the AI model
kind = "gesture"
clip = "clips/wave.vrma"      # the animation
expression = "smile"          # the face while it plays
needs = ["arms"]
fallback = "smile"            # when it cannot be shown
```

| Kind | What it does | What it can play |
|---|---|---|
| `expression` | Holds a face | `expression`, `weight`, `hold`, `set` |
| `gesture` | Plays an animation once | `clip`, `expression`, `set`, `lift` |
| `reaction` | A face and an animation together | The same as both |
| `part` | Moves an extra part for a while, such as wings | `set`, `hold` |

| What plays | What it is |
|---|---|
| `clip` | An animation file made by the author |
| `expression` | A face of the model: one of VRM's own, such as `happy`, or one the author added |
| `set` | Sets a driver: a small computed motion of an extra part, such as a wing beat |
| `computed` | A motion Heem works out itself: `laugh-shake` or `eye-roll` |
| `lift` | Leaves the floor by this many metres while it plays |

**Rules for tags:**

- There is no limit to how many. Every tag that is switched on is in the
  prompt, so a long list makes it harder to choose the right one, most of all
  for a small model at home. Above 20 a warning says so, with about how many
  tokens they take: 20 for each tag. The figure can still be added. 20 is a
  guess; nothing was measured.
- The warning counts the tags that are switched on. An admin can so shorten a
  long list.
- A name is lower-case letters from a to z, digits and hyphens, at most 30.
  It starts with a letter, and no two tags share one.
- `does` and `when` are required, one line each, at most 120 characters,
  without square brackets.
- The nine common names keep their meaning on every figure: smile, laugh,
  think, surprised, sad, wink, eye-roll, nod and shake. A figure may leave
  some out.
- `listen`, `end`, `pause` and `converse` belong to the system and cannot be
  used.

### An object in the hand

A figure can take out a small object, such as a spoon, while a tag plays. An
animation moves the bones of a person and the faces, and cannot show or hide
a part of the model. So the object is a shape of the model:

1. It is part of the model and hangs from the bone of the hand, tucked away
   inside the body.
2. An expression of its own, such as `spoon`, brings it out.
3. The tag plays the animation with that expression.

The bee uses such a shape to tuck its stinger away, as one of its looks. No
tag uses one yet: the example figure of the kit is the first.

### What it does by itself: the states

```toml
[states]
idle = "clips/idle.vrma"
listening = "clips/listen.vrma"
thinking = "clips/think.vrma"
speaking = "clips/idle.vrma"
muted = "clips/stand.vrma"
asleep = "clips/asleep.vrma"

[clips]
idle = { loops = true }
walk = { loops = true, stride = 0.186, cycle = 0.6 }
```

- **Only `idle` is required.** A state that is missing shows `idle`.
- **A state has one animation.** Several for `idle`, in turn, come later.
- **Not used yet:** the states `waiting`, `walking`, `flying` and
  `winding-down`, and the table `[events]`. They may be in the file, and the
  format says which are not played yet.

### What needs no animation

Every figure gets these from Heem, when the model has the shapes for them:

| Motion | What the model needs |
|---|---|
| Blinking | The VRM expression `blink` |
| The mouth, by the loudness of the voice | The VRM expression `aa` |
| Looking at something | VRM's look-at |
| Nod and shake of the head | The head bone |
| Swinging hair, ears or a tail | VRM's spring bones |

### Looks

An option is a choice a person makes for their assistant, such as a colour.
It stays as it is in [figure data](figure-data.md#options-applied-at-load).
The `label` of an option and of each choice is read from now on, so that the
admin panel needs no list of its own.

## Only figure files

**A `.vfigure` file is the one way to add a figure.** A plain `.vrm` model is
refused, and the page says how to make a figure file of it with the kit. So
every figure can do something.

**The smallest figure file** is a model, one animation for `idle`, and the
required fields. A character from VRoid Studio becomes a figure by adding
those, with animations copied from the kit.

## A kit to make figures with

The kit is a folder that works without our repository. It is offered as a
download on the Figures page of the admin panel. Heem itself does not make
figures: a person does, or an AI agent of theirs such as Claude Code.

| In the kit | For | Now |
|---|---|---|
| The format, as one document with every field and the common mistakes | People and AI agents | Spread over design files |
| A small figure that passes every check, to start from | People and AI agents | Missing |
| Animations to copy: idle, listening, thinking, standing, asleep and a wave. They turn the bones of a person by their VRM names, so they play on any VRM model. On a body unlike a chibi's a hand may miss the chin | People and AI agents | Inside our three figures |
| `figure-check`: reads a figure file and says what is wrong, in words or as JSON | The maker, the agent, and the server at every upload | Designed, not built |
| `figure-sheet`: one picture of every tag, state and look | An agent, which must see its own work | Partly: our own scripts make sheets of poses and faces |
| Instructions for an agent that builds a figure in Blender | AI agents | Our three figures were made this way, with `figures/common` |

**How an agent makes one:** it builds the model and the animations in
Blender by script, packs them, runs `figure-check`, looks at the sheet, and
repeats until both are good. The person then adds the file in the admin
panel.

**How a person makes one by hand:** any tool that writes VRM 1.0 and VRM
Animation will do, such as Blender with the VRM Add-on. They write
`figure.toml` in a text editor and zip the folder. The server takes a zip
that is compressed too.

## What changes in our code

These were found by reading the code on 2 January 2027. Each would surprise
somebody who makes a figure.

| Today | Change |
|---|---|
| The prompt knows only the three built-in manifests (`FIGURE_MANIFESTS`) | The tags are read from the figure's own file |
| The admin panel has its own list of figures and looks | The server sends the list |
| One tag without `does`, `when` or `kind` loses every tag of the figure | The check refuses the file and names the tag |
| A tag after the 20th is left out without a word (`MAX_FIGURE_TAGS`) | Every tag is offered, and above 20 there is a warning |
| `nod` and `shake` always use our own motion, also when the author made a clip | The author's clip plays when there is one |
| The face in the clip of a gesture is not played, only the bones | The face plays too |
| A gesture moves only bones that the clip of the current state also holds | It moves every bone of its clip |
| A picture can hang only on a look | `preview` holds the picture of the whole figure |

## Verified and assumed

Verified in the code on 2 January 2027:

- Tags are read from the manifest for the prompt, for the check of a reply
  and on the device. No list of names stands in the way of a new tag.
- The required fields today are `format`, `id`, `name`, `version`, `model`
  and an `idle` state with a clip that is in the file.
- The rotations of a clip are stored for the normalised bones of a person
  and applied to those of the model.
- The reader opens zip files without compression only. The server needs
  the `deflate` feature of the `zip` crate for files that people zip
  themselves.

Looked up on 2 January 2027, one search for each name: `.vaf` is in use, for
Visual Studio and for others. Nothing was found for `.vfigure` and
`.vafig`. A search does not prove that a name is free.

Assumed:

- That our clips look acceptable on a model with the proportions of a
  grown person. To be seen on one real export of VRoid Studio.

## Open questions

None at the moment. A reading is under "To confirm" in
[the open questions](../../../open-questions.md#your-own-assistant-figures-and-voices).
