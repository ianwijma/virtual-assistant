# Character control

How an assistant's character is controlled: by the AI model, by the
voice, and by what happens in the system. Part of
[the voice design](README.md). How the character looks is in
[assistant visuals](../../visual/assistant-visuals.md); the tags
themselves are in [reply tags](reply-tags.md). What is decided for the
character's technical side, such as its configuration and what the
server sends to drive it, is in [character](character.md); this file
follows it. How a figure is loaded, animated and drawn on a device is in
[the figure framework](../figure/README.md).

Status: agreed by the owner. Nothing here is built yet. Details can still
change while it is built.

## Design

- **The AI model controls the character** through the
  [reply tags](reply-tags.md) in its reply.
- **Not every character has the same tags.** A figure declares which
  tags it has and what each one does. The model is told this, so that it
  can choose well which tag to use, where and when.
  This is read as: a figure may have tags of its own beyond the nine of
  the first list, and may leave some of the nine out.
- **The model controls what the character does within a reply.** The
  states that follow from the system, such as listening and thinking,
  and the character's automatic life, such as blinking, are driven by
  the system.
- **A person can import a character into the system.** This may come
  after the first release. See
  [assistant visuals](../../visual/assistant-visuals.md).
- **The model chooses what the character means to do, and the system
  chooses where.** The model never names a place on the screen, since it
  does not know the layout. A figure can declare movement tags like any
  other tag, such as pacing while it thinks aloud, coming closer,
  stepping back, looking at what it shows, or looking away. The system
  turns each into a place and a path that fit the screen. Without such a
  tag the system moves the character itself: it walks to stay in view
  and turns to a card as it appears. The three figures of the first
  release have these tags, as they are made to support as many tags and
  movements as possible.
- **The framework for figures is developed on the three figures of the
  first release:** a bee, an axolotl and a butterfly. Between them they
  have what a framework must handle beyond a person's body: wings,
  feelers, gills and a tail, and options a person can set, such as
  colours and wing patterns. See
  [assistant visuals](../../visual/assistant-visuals.md).
- **The project's own figures are published under CC BY-SA 4.0,** with
  their Blender files in the repository as the form to change them in.
  Creative Commons lists CC BY-SA 4.0 as compatible one way with GPLv3,
  so a figure can ship inside the GPLv3 project and in hardware that is
  sold. The figure's VRM meta says the same: commercial use, passing on
  and changes allowed, with credit and the same licence.
- **A character tag does not change the voice in the first release.** The
  default local voices cannot laugh, and of the cloud voices only
  Cartesia's streaming connection takes a laughter tag. Later a figure's
  tag may name a voice tag that is sent along where the assistant's
  voice supports it.
- **In the first release a tag's time comes from the voice's own
  timings,** for every voice, as in the section on timing below. The
  estimate from the text is the fallback.
- **A local voice's timings come from running its voice file directly.**
  sherpa-onnx returns only the samples and the sample rate, so Piper and
  Kokoro are run with the `ort` crate, on a voice file the server has
  changed to give its durations. The mouth follows loudness. See
  [text to speech](text-to-speech.md) and
  [the research](../../../reference/tag-timing.md).
- **The figure is drawn with three.js and `@pixiv/three-vrm`** on a
  canvas in the shared web UI, on every client: the desktop, the phone
  and tablet app, and later the voice page. The Rust core decides the
  pose and the behaviour, so the character acts the same on every
  client. See [the figure framework](../figure/README.md).

## Three sources of control

The character on a device is moved by three things at once:

| Source | What it controls | Where it is decided |
|---|---|---|
| The AI model | Expressions and gestures, through reply tags, at chosen moments in what is said | On the server, from the model's reply |
| The voice | The mouth, while the character speaks | On the device, from the audio it plays |
| The system | The state (idle, listening, thinking and so on), reactions to events, walking to stay in view, blinking and breathing | On the device, from messages the server already sends and from the screen's layout |

The server checks and times the tags. The device works out all the
animation in the shared Rust core, so that the character behaves the
same on every client, and the web UI draws the pose it is given.

## The figure package and its manifest

A figure is one package: the model, its animation clips, and a
**manifest** that says what the figure can do. The manifest is what the
model is told about, and what the device animates from.

```text
drop/
  figure.toml        the manifest
  drop.vrm           the model: glTF 2.0 with the VRM 1.0 extensions
  clips/*.vrma       animation clips, in the VRM Animation format
  LICENCE            the licence of the figure
  preview.png        a picture for the admin panel
```

The manifest is TOML, since it is written by hand. A shortened example:

```toml
format = 1                  # the manifest format, a whole number
id = "drop"
version = "1.2.0"           # the figure's own version
model = "drop.vrm"
parts = ["arms", "legs", "ears"]
moves = "walk"              # walk, float or none
depth = [0.6, 1.0]          # how much smaller it may get by walking away

[[tag]]
name = "smile"
does = "Smiles warmly"
when = "Something is pleasant, or the person thanks you"
kind = "expression"         # held on the face
expression = "happy"
weight = 0.7

[[tag]]
name = "wave"
does = "Waves one hand"
when = "Greeting someone or saying goodbye"
kind = "gesture"            # a clip that plays once
clip = "clips/wave.vrma"
needs = ["arms"]
fallback = "smile"

[states]
idle = ["clips/breathe.vrma", "clips/look-around.vrma"]
listening = "clips/listen.vrma"
thinking = "clips/hand-at-chin.vrma"
asleep = "clips/sleep.vrma"

[events]
notification = "clips/light-bulb.vrma"
timer-ringing = "clips/point-at-timer.vrma"
```

What a manifest declares:

| Part | What it holds |
|---|---|
| Identity | Id, name, the figure's version, the manifest format, the licence |
| Parts | Optional parts the figure has, such as arms, legs, ears, a tail or a screen for a face. A tag or clip that needs a part names it |
| Tags | Each tag's name, what it does and when to use it (both sent to the model), its kind, what it plays, how long it holds, the parts it needs, and its fallback |
| Expressions | The face shapes the tags and states use, by their VRM names |
| Gestures | The clips that play once, such as a wave or a drum roll |
| Mouth | Which shapes the mouth has: one open shape, or the five VRM vowel shapes |
| States | The clips for each state the system knows. Idle can have several, with weights, so that it does not loop the same way |
| Events | A reaction for each system event the figure wants to show |
| Movement | Whether it walks, floats or stays put, its walking speed, and how far it may walk into the room |

Tag kinds:

- An **expression** is held on the face until the next expression, until
  a time set in the manifest, or until the reply ends. Then the face
  returns to neutral.
- A **gesture** is a clip that plays once.
- A **reaction** is both, such as a laugh with the shoulders shaking.

**Options.** A figure can declare options a person sets for their
assistant, such as the axolotl's colours, the butterfly's wing pattern or
an accessory. An option is a named list of choices; each choice names
what it changes in the model: colours of materials, a texture, parts
that are shown or hidden, or a shape of the body held at a fixed weight. An option never changes the bones, so every
clip and tag works with every choice. The chosen values are kept in the
assistant's configuration, not in the figure. A shortened example:

```toml
[[option]]
name = "colour"
label = "Colour"

[[option.choice]]
name = "gold"
label = "Gold"
textures = { body = "textures/body-gold.png", face = "textures/face-gold.png" }
```

**What the three figures ask of the framework.**

| Figure | Parts beyond a person's body | Own tags it could have | Options |
|---|---|---|---|
| Bee | Wings, feelers, a striped body | Buzz its wings, hover, a waggle dance | Seven kinds of bee and one accessory, as built |
| Axolotl | Gills, a finned tail | Flare its gills, swish its tail, float | Colours |
| Butterfly | Four large wings, feelers | Flutter, fold its wings, spread them wide | Wing pattern |

**Common tags and a figure's own tags.** The nine tags of the first list
(smile, laugh, think, surprised, sad, wink, eye-roll, nod and shake) are
the common tags. A figure uses their names when it has them, so that
"smile" means the same on every figure. A figure may add its own, such
as `[[drum-roll]]` or `[[wag-tail]]`. A figure's own tag must not reuse
the name of a common tag or of a tag of the system, such as `[[listen]]`.

**Fallbacks.** The model is told only the tags the figure has, so a
missing tag is rare. A fallback is used when a tag cannot be shown where
it is: a gesture that needs arms, on a device that shows only the head;
or a tag that a device's app is too old for. The order:

1. The tag's own fallback, from the manifest.
2. A fixed table for the common tags, such as laugh to smile and wink to
   smile.
3. Nothing. The tag is dropped and logged.

**Versions.**

- The manifest format is one whole number. Adding a field never breaks
  anything; a reader ignores what it does not know, as in
  [the protocol](../server/protocol.md).
- A figure has its own version. Devices keep a figure by the hash of its
  contents, so a new version is fetched once.
- Tag names stay stable across a figure's versions. A tag that a new
  version drops is simply no longer offered.

## Importing a figure

A person can import a character. An imported model, such as a VRM file
made elsewhere, comes without our manifest. The system then makes one.

**What can be imported.** Importing comes after the first release, and
VRM 1.0 and VRM 0.x are imported; plain glTF is not. This is answered in
[assistant visuals](../../visual/assistant-visuals.md).
What each file would give:

| File | What it gives without a manifest |
|---|---|
| VRM 1.0 | Everything VRM defines: the bone map, the moods, the mouth shapes, blinking and gaze |
| VRM 0.x | The same, once converted on import. Many existing models are in this older version |
| Plain glTF or GLB | Only what the file has. Without a bone map it gets face tags at best, and does not walk |

**A default manifest is made from the VRM presets.** The common tags map
onto them:

| Common tag | Made from |
|---|---|
| smile | The `happy` preset, at part weight |
| laugh | `happy` at full weight, with a shared clip |
| sad | `sad` |
| surprised | `surprised` |
| wink | `blinkLeft` |
| eye-roll | A gaze movement, through VRM's look-at |
| nod, shake | A movement of the head bone, which every VRM has |
| think | A shared clip of a hand at the chin, with the eyes looking up |

- **The project ships a library of shared clips,** made for the humanoid
  bones of VRM: walking, idle breathing, a wave, thinking, nodding. VRM
  names its bones the same way in every model, so one clip plays on any
  imported figure. On proportions far from a chibi's, a clip may look
  off; that is accepted.
- **A figure's own expressions are found and offered.** Custom
  expressions in the file are listed as possible tags, switched off until
  the person gives each a description and says when to use it.
- **An editor in the admin panel** shows each tag played on the figure,
  lets the person change the mapping, write the descriptions, and switch
  tags on and off. It can come after import itself: the default manifest
  works without it.

**What is checked on import:**

- The file's size, against a limit.
- Triangles, bones, materials and textures, against the budgets below.
  Above the budget the figure is accepted with a warning that it may be
  slow on a tablet of about five years old. Far above it, it is refused.
- That the file loads, and that every part the manifest names exists.
- The licence. A VRM file carries its author and its terms, such as
  whether it may be used commercially and whether it may be passed on.
  These are shown. The person confirms that they may use the figure, and
  that note is kept with it. An imported figure is never shared outside
  the household and never published by the project.

**Where it is kept.** The figure package is stored on the server, with
the assistant it belongs to: with the household's data for a household
assistant, with the person's data for their own. Each device that shows
that assistant downloads it once, by the hash of its contents, and keeps
a copy, so the character still shows while home cannot be reached. Only
the manifest's tag lines go to the AI model, never the model file.

## How the manifest reaches the model

**What is put in the prompt.** On a device that shows the character, the
system prompt gets a short section, made from the manifest:

```text
You appear on this screen as a small character. You can make it act by
putting a tag in your reply where the action should happen. Most
sentences need none; use at most one in a sentence.
[[smile]] smiles warmly. When something is pleasant, or you are thanked.
[[wave]] waves a hand. When greeting someone or saying goodbye.
...
```

- **Each tag is one line:** its name, what it does, and when to use it.
  The manifest's text is used as written, so a figure's author writes it
  for the model.
- **About 15 to 20 tokens a line.** Nine tags cost about 150 to 200
  tokens; twenty about 300 to 400. A figure offers at most 20 tags to the
  model. A small local model follows a short list better than a long
  one.
- **The section is the same for every request** to that assistant on a
  device with a character. It sits in the fixed part of the prompt, so a
  provider that caches prompts can reuse it.
- **The device decides what is offered,** as now: no character, no
  character tags. The capability "Character" grows a detail: which view
  of the character the device shows (the whole figure on a stage, the
  figure without room to walk, or only the head), and which manifest
  format its app knows. Tags that need what the view cannot show
  are left out of the prompt.
- **The model's history keeps the tags** of the clauses that were heard,
  so it sees what the character did.

**Checking the tags as they arrive.** The reply streams in. The server
cuts out each tag, as now, and then:

1. Checks the name against the tags offered in this request: the tags of
   the system, those of the device, and the figure's. Any other tag is
   removed and logged, with the assistant, the figure and the model, so
   that an admin can see a model that misuses tags.
2. Checks a value, such as the length of a pause, against its range. A
   pause may be 0 to 5000 ms; one outside that is removed and logged.
3. Keeps at most two character tags in a clause, so that a weak model
   cannot make the character twitch.
4. Records, for each tag it keeps, the clause it is in and where in that
   clause's text it stood.

## Timing tags against the spoken words

This is how a tag is lined up with the speech, from
[reply tags](reply-tags.md). The first release uses the voice's own
timings for every voice.

- **The server turns the tag's place in the clause into a time from the
  clause's start,** using the voice's timings. Cartesia gives the time of
  each word, and of each phoneme if asked. ElevenLabs gives the time of
  each character. Piper and Kokoro are to give the duration of each
  sound, from a patched voice file; reading it out is still to be built. The timings come with the audio they cover.
- **When the voice gives none, or the timings fail,** the time is
  estimated from the tag's place in the text, as a share of the clause's
  length in audio, with the silence at the start and end of the clause's
  audio left out first. This is better than the clause's start for a tag
  in the middle of a long clause.
- **A tag event** goes to the device with the clause, the time within
  it and the sample at which the clause starts in the sound. The sound
  reaches the device as one stream of chunks that does not mark where a
  clause starts, so the device fires the tag from that sample by its own
  clock.
- **A tag event can arrive after its moment,** because the times of the
  words come with the last speech chunk of a clause. The device then
  fires the tag at once, as long as its clause is still playing or has
  only just ended. The sound is never held back for a tag.
- **A tag before any words** takes effect when the first clause starts.
  A tag that stands before a clause's words takes effect when that
  clause starts. **A tag at the end** takes effect when the last clause has finished
  playing. "Keep listening" and "end" always take effect after the
  whole answer, wherever they stand.
- **A typed reply,** shown and not spoken, fires each tag when its place
  in the text is shown, and "keep listening" and "end" when the message
  is complete.
- **When the person interrupts,** the tags of clauses not yet played are
  dropped, as the clauses themselves are.
- **A clause that gets no sound,** such as when the voice fails for it,
  is treated like a clause that is never played: its character tags and
  pauses are dropped. "Keep listening" and "end" still take effect after the answer.
- **A tag never cuts the clause.** Cutting at every tag would line the
  tag up exactly, but makes shorter clauses, more calls to the voice, and
  speech that sounds broken: longer pauses at the joins, and a last word
  before the cut that is stretched. Tags and speech are timed without
  compromising the voice.

## The mouth

The mouth moves when the character talks, by loudness first, as below.
This is answered in
[assistant visuals](../../visual/assistant-visuals.md).

| Way | How | Gains | Costs |
|---|---|---|---|
| Loudness | The device measures how loud the audio is as it plays, every 20 ms, and opens the mouth that far | Works with every voice, needs nothing from the server, cannot drift from the sound | One mouth shape only, so it flaps |
| Timings from the voice | The voice's phoneme or character timings are turned into the five VRM mouth shapes and sent with the audio | Real mouth shapes | Only some voices give timings; English spelling is a poor guide to sound |
| Analysis on the device | The device recognises vowels in the audio as it plays | Real mouth shapes from any voice | More work for a tablet, and a model to tune |

- **Loudness first,** on the device. The device already holds the
  samples and knows exactly when each one plays. A chibi's small mouth
  hides most of what this lacks. Computing loudness on the server, as
  Open-LLM-VTuber does, is not needed.
- **Mouth shapes from timings later,** where the voice gives them. They
  travel with the clause's audio, and they do not delay the first sound.
  Where a part of a clause has no timings, loudness covers it.
- **Analysis on the device is left for later.** No suitable open project
  was found outside game engines.
- **An expression that uses the mouth,** such as a laugh, damps the
  speaking mouth while it shows. VRM's override setting does this.

## Behaviour the model does not drive

The character starts from the state of the device, which the server
already sends, as in [character](character.md): idle, listening,
thinking, speaking, follow-up, refusing and ringing, with the flags
muted, winding down before a conversation closes, and a notification
arrived. To these the device adds what it knows itself: asleep in the
dark, and home not reachable. Waiting and not recognised, from
[assistant visuals](../../visual/assistant-visuals.md) and
[the tablet](../../visual/tablet.md), follow from the conversation and
from who was recognised, which the server also sends.

**Layers.** Each layer adds to the ones below it. They are worked out in
finer detail, with the channels and the computed movement, in
[animation](../figure/animation.md).

| Layer | Driven by | Examples |
|---|---|---|
| 1. State | The system | Idle, listening, thinking, speaking, muted, asleep |
| 2. Movement | The screen's layout | Walking to stay in view, coming closer, walking deeper into the room |
| 3. Reaction | System events | A light bulb when a notification comes in, pointing at a timer that rings |
| 4. Tag | The AI model | Expressions and gestures |
| 5. Mouth | The voice | Speaking |
| 6. Automatic life | The device, always | Blinking, breathing, gaze, ears and hair that swing |

**Rules, so that they do not fight:**

- **The body has channels:** the face, the head, the arms, and the whole
  body. An action claims the channels it needs, from the manifest. It
  replaces the layers below it on those channels only, and blends in and
  out.
- **When two want the same channel,** the order is: a timer or alarm
  that rings, then a tag during speech, then any other reaction, then the
  state.
- **A tag is late or not at all.** A gesture that cannot play within a
  moment of its place in the speech, such as while the character walks
  and needs its legs, is dropped. An expression on the face still plays,
  since walking does not need the face.
- **Tags play only during a reply.** Outside one, the model has no
  control over the character.
- **A change of state wins over a tag** when the person acts: talking
  over the assistant puts the character in listening at once.
- **Automatic life gives way.** Blinking pauses during a wink and during
  an expression with closed eyes; gaze pauses during an eye roll. VRM's
  override settings describe exactly this.
- **Walking is the layout's.** When a card appears where the character
  stands, the character stands still and the card is placed so that it
  never covers its head, as decisions 357 and 358 say. When something
  other than a card, such as a sheet or a change of layout, leaves the
  character out of view, the layout gives it a free place and a depth,
  and the character walks there. The manifest says how it walks and how
  far into the room it may go; the screen says where. A figure that
  cannot walk floats, or stays where it is.
- **System events are a fixed list** that the system owns. They come
  from what the server already sends, the state of the device and its
  flags, such as a notification arrived and ringing, and from what the
  device knows itself, such as home not reachable. A figure maps the
  ones it wants to a reaction. One it does not map gets none. An event
  the server does not send yet, such as a timer set, is added to the
  protocol only when a behaviour needs it, as
  [character](character.md) says.
- **With reduced motion,** the character fades out where it stands and in
  at its new place, instead of walking. See
  [assistant visuals](../../visual/assistant-visuals.md).

## The figure format and how it is drawn

**The format is VRM 1.0.** A VRM file is a glTF 2.0 file with extensions.
What VRM gives that plain glTF does not:

| VRM part | What it gives |
|---|---|
| Humanoid | Fixed names for the bones, 15 of them required, so one clip plays on any figure |
| Expressions | Presets for five moods, five mouth shapes, blinking and gaze, plus a figure's own, each with settings for how it gives way to blinking, gaze and the mouth |
| Look-at | Where the eyes look, by bones or by shapes |
| Spring bones | Ears, a tail and hair that swing by themselves |
| MToon | A toon material with outlines: the base of the two-dimensional look |
| Meta | The author and the licence terms of the figure |
| VRM Animation | A clip format for the humanoid bones, expressions and gaze |

Plain glTF would need all of this invented by us, in the manifest. VRM
1.0 is the route, as answered in
[assistant visuals](../../visual/assistant-visuals.md).

**The Blender pipeline:**

1. Model the figure in Blender, with the humanoid bones and shape keys
   for each expression and mouth shape.
2. Make each clip as a Blender action.
3. Export the model with the VRM Add-on for Blender, and the clips as
   VRM Animation files.
4. Write the manifest by hand.
5. Run a check tool from the repository, which tests the manifest
   against the model and the budgets.

**What the shared Rust core does,** in the `figure` crate, used by every
client that shows the character:

- Load and check a figure package, and keep it by its hash.
- Sample and blend clips, with the channels as masks.
- Run the layers, the states and the behaviour.
- Gaze and the mouth.
- Hand the pose to the web UI each frame: the bones and the face's
  weights.

**What the web UI does,** in a small TypeScript module of the shared
component library:

- Own the canvas, and load the `.vrm` with three.js and three-vrm.
- Apply the pose it is given, and draw the figure in its painted colours
  through WebGL 2.

Which side runs the spring bones, and how the pose crosses to the page
each frame, is an open question in
[the figure framework](../figure/README.md#open-questions).

**Budgets for a tablet that is always on** are in
[rendering](../figure/rendering.md), with the frame rates. They are
starting points, to be measured on a real tablet of about five years old. Only the
character's part of the screen is drawn again; the backdrop and the glass
are separate.

What each client gives the framework, and how the figure is animated and
drawn, are set out in
[the figure framework](../figure/README.md).

**An art style, such as the two-dimensional look,** is a material and a
pass over the picture, not another figure: for the two-dimensional look, MToon's flat
shading and outlines, flat light, and a pose that changes on every other
frame, as in drawn animation. The same model and clips are used. The
first release chooses no style and draws the figures in their painted
colours with ordinary soft shading; a style can be added later.

## Prior art

| Project | How the model drives the figure | Take | Avoid |
|---|---|---|---|
| [ChatVRM](https://github.com/pixiv/ChatVRM) (pixiv, MIT, archived) | The prompt lists five moods, `[happy]` and so on, with example lines. The mouth opens with the loudness of the audio as it plays. Blinking stops while a mood shows | A short list with examples; loudness on the device | Moods as the only kind of tag |
| [Open-LLM-VTuber](https://github.com/Open-LLM-VTuber/Open-LLM-VTuber) (MIT, its Live2D samples apart) | Each model has a map of mood words to its expressions. The words go into the system prompt as `[joy]`, `[anger]`, and are cut out before speech. Loudness is computed on the server every 20 ms and sent with the audio | Tags per figure, offered to the model from the figure itself | Live2D; loudness on the server |
| [SillyTavern character expressions](https://docs.sillytavern.app/extensions/expression-images/) (AGPL-3.0) | A classifier, or the main model, picks one of up to 28 moods for the whole message after it is written. A fallback picture shows for a mood without one | The fallback | One mood per message, and a second call that adds latency |
| [three-vrm](https://github.com/pixiv/three-vrm) (MIT) | A library, not an assistant: VRM expressions, gaze, spring bones and MToon in the browser | What draws our figures, with three.js | |
| Tags in voices | ElevenLabs v3 has tags such as `[laughs]` in the text, not on its standard streaming connection. Cartesia has `[laughter]` and a mood tag, the mood in beta | Later, a tag could make the voice laugh too | |
| [Rhubarb Lip Sync](https://github.com/DanielSWolf/rhubarb-lip-sync) (MIT), [uLipSync](https://github.com/hecomi/uLipSync) (MIT) | Mouth shapes from audio: Rhubarb from a whole recording, uLipSync live, inside Unity | The idea for later analysis on the device | Rhubarb for live speech |

Live2D and Spine stay ruled out, as in
[assistant visuals](../../visual/assistant-visuals.md).

## Verified and assumed

Verified on 29 November 2026, from each project's own pages and source:

- VRM 1.0 expression presets: happy, angry, sad, relaxed, surprised;
  aa, ih, ou, ee, oh; blink, blinkLeft, blinkRight; lookUp, lookDown,
  lookLeft, lookRight; and neutral. Custom expressions are allowed and
  may not reuse a preset's name. Each expression has overrides for
  blinking, gaze and the mouth (none, block or blend). From the
  specification in vrm-c/vrm-specification.
- VRM's humanoid has 15 required bones: hips, spine, head, and the upper
  leg, lower leg, foot, upper arm, lower arm and hand on each side.
- VRM 1.0 also defines spring bones, node constraints, the MToon
  material with outlines, and the VRM Animation format.
- A VRM file's meta carries who may use it as an avatar, whether it may
  be used commercially and by companies, whether it may be passed on or
  changed, and a licence link.
- Licences, from GitHub: three-vrm, UniVRM, the VRM Add-on for Blender,
  uLipSync, ChatVRM and Open-LLM-VTuber are MIT; Open-LLM-VTuber's
  Live2D samples are apart. Rhubarb Lip Sync is MIT. The gltf crate is
  under MIT or Apache 2.0, from crates.io.
  sherpa-onnx and Kokoro are Apache 2.0. Piper's current engine,
  piper1-gpl, is GPL-3.0; the voices carry their own terms. SillyTavern
  is AGPL-3.0.
- ChatVRM's prompt lists five moods with example lines; its mouth
  follows the loudness of the playing audio and drives one mouth shape.
- Open-LLM-VTuber puts the keys of a model's mood map into the prompt as
  `[key]` and computes loudness per 20 ms on the server.
- SillyTavern picks one mood per message, from 28 by default, with a
  fallback picture.
- ElevenLabs' streaming connection returns the start and length of each
  character, and no phonemes. Its v3 tags are not on that connection.
- Cartesia's streaming connection returns word times and phoneme times
  on request. `[laughter]` makes the voice laugh; mood tags are in beta.
- Piper has experimental alignments: the number of audio samples for
  each phoneme, after a voice's model file is patched. Checked again on
  29 November 2026 in piper1-gpl's ALIGNMENTS.md: both its Python and
  its C++ interfaces return them; a voice is patched on disk, or at load
  time in Python.
- Kokoro's own Python pipeline gives each word a start and an end, from
  the model's predicted durations.
- sherpa-onnx's C interface returns only the samples and the sample rate
  of generated speech. Checked again on 29 November 2026 in its c-api.h:
  no text-to-speech call returns timings. Its forced aligner times words
  in existing audio, which is a separate tool. On 2 December 2026:
  sherpa-onnx 1.13.8 loads a patched Piper voice and gives the same
  audio, but its interface still keeps only the first model output, read
  from its source and not built. Version 2.0 removed espeak-ng and
  piper-phonemize. Run directly with `ort` on the development machine, a
  changed Piper voice gives audio and a duration for each phoneme, and
  the durations add up to the audio's length. Nothing was run on ARM64.
  See [the research](../../../reference/tag-timing.md).
- Creative Commons lists CC BY-SA 4.0 as compatible with GPLv3, one way
  only: from CC BY-SA 4.0 into GPLv3. From its wiki page on the matter,
  29 November 2026.
- VRChat's mobile limits: 7,500 triangles for "Excellent" and 10,000 for
  "Good"; 75 bones for "Excellent"; 10 MB of textures for "Excellent".
- Measured on 2 December 2026, while streaming: ElevenLabs' timings
  arrive in the same message as the audio they cover, and Cartesia's
  slightly before it. Against the spoken audio they are right within -57
  to +130 ms for ElevenLabs and within about 47 to 74 ms for Cartesia.

Assumed:

- About four characters a token for English, so a tag's line costs 15 to
  20 tokens.
- Shared clips play acceptably on imported figures with other
  proportions.
- VRM 0.x files can be converted to 1.0 on import. That the VRM Add-on
  for Blender exports VRM Animation files was checked on 29 November
  2026: they pass the Khronos glTF Validator and play in three-vrm. See
  [standards](../figure/standards.md).
- The VRM specification itself may be implemented freely. Its
  repository states no licence, checked again on 29 November 2026; the
  VRM Public License covers models, not the specification.
- WebGL 2 in the web view of a tablet of about five years old is fast
  enough for the character. Nothing was measured.
- The budgets keep a tablet of about five years old cool and its frame rate steady. No
  measurements were found.

## Open questions

- A character tag that fires after the answer (at the end of the reply)
  holds an expression. The design says an expression holds until the next
  expression, a time set in the manifest, or the end of the reply. After
  the answer the reply has already ended. How long does such an expression
  show when its tag sets no `hold` time?
  Suggested answer: 1.5 seconds, then it returns to neutral over the slow
  time (420 ms). A tag's own `hold` still wins.
- When the person says "stop" while the assistant speaks, the state goes
  from speaking to idle, not to listening. The design drops the tags not
  yet played when the person interrupts ("When the person interrupts"),
  but does not say whether "stop" counts as interrupting for the
  character tags that fire after the answer. Today the figure still plays
  them, so it may wave after being told to stop.
  Suggested answer: "stop" counts as interrupting. The tags not yet
  played are dropped, the character tags after the answer among them; the
  device knows it from its own stopped playback. "Keep listening" and
  "end" are not character tags and are not affected.
