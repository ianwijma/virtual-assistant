# Figure data

What a figure is made of at run time, how its package is loaded, kept
and checked on a device, and how a figure is made. Part of
[the figure framework](README.md). The package and its manifest are
set out in [character control](../voice/character-control.md); this
file builds on them.

Status: agreed by the owner. Nothing here is built yet. Details can still
change while it is built.

## Design

- **A figure is a VRM 1.0 model, made in Blender,** exported with the VRM
  Add-on for Blender.
- **Parts a person does not have are extra bones,** such as wings,
  feelers, gills and a tail.
- **An option never changes the bones,** so every clip and tag works with
  every choice. The chosen values are kept in the assistant's
  configuration, not in the figure. From
  [character control](../voice/character-control.md).
- **The project's own figures are published under CC BY-SA 4.0,** with
  their Blender files in the repository.
- **Each colour, kind or pattern is one small painted texture,** as built.
  There is no colour mask and no shader of our own, and an assistant has
  no colour of its own to set. A person picks a figure and one of its
  kinds, colours or patterns.
- **The figures add expressions of their own,** as built: an open-eyed
  `smile`, a `yawn`, the bee's body shapes, and a pointing hand on each
  side. The `smile` tag shows the open-eyed `smile`. `happy` is a laugh
  with closed eyes, and the laugh tag uses it.
- **The blush is painted into the body texture,** as built, and is not a
  see-through part.

## The skeleton

**The humanoid bones a chibi needs.** VRM requires 15 bones and allows
more. A chibi with short arms, mitten hands and a large head needs few of
the others:

| Bone | VRM requires it | For our figures | Why |
|---|---|---|---|
| hips, spine, head | Yes | Yes | |
| Upper arm, lower arm, hand, on each side | Yes | Yes | |
| Upper leg, lower leg, foot, on each side | Yes | Yes | |
| chest | No | Yes | Breathing, the shake of a laugh, turning the upper body towards a card |
| neck | No | Yes | Looking at something is shared between the head and the neck, so the head does not snap |
| Shoulders | No | Yes | A short arm cannot wave or point high without them |
| upperChest | No | No | A chibi's body is too short to bend in three places |
| Fingers | No | No | Mitten hands. A thumb may come with a later figure |
| Toes, jaw | No | No | The mouth is moved by shapes, not by a jaw |
| Eyes | No | Only if the face moves its eyes by bones | See "The face" below |

That is 19 humanoid bones, or 21 with eyes.

**Rest pose and direction.** A VRM 1.0 model faces +Z; VRM 0.x faced the
other way. Our figures are modelled in the T-pose that VRM Animation asks
for, arms out to the side. VRM 1.0 does not fix the axes of each bone, so
a clip is applied to a "normalised" copy of the humanoid bones and
carried over to the model's own bones, as three-vrm does. A clip then
plays on any VRM figure, whatever the bones' axes.

**Extra bones follow a naming rule,** so that the framework and the check
tool recognise them:

- **Lower-case words joined by hyphens,** the kind of part first:
  `wing-fore`, `feeler`, `gill-top`, `tail`.
- **A side ends in `.L` or `.R`,** as Blender names them, so that
  Blender's mirroring works.
- **A chain is numbered from its root outward:** `feeler.L.1`,
  `feeler.L.2`, `tail.3`.
- **Each part hangs from a humanoid bone:** feelers, gills and ears from
  the head; wings from the chest; a tail and a bee's abdomen from the
  hips.
- **The kinds the framework knows** are `wing-fore`, `wing-hind`,
  `feeler`, `gill-top`, `gill-mid`, `gill-low`, `tail`, `abdomen`, `ear`
  and `hair`, and `prop-` followed by a name for a small object such as a
  light bulb. A figure may use another kind; it then gets springs and
  drivers only from its manifest, and no shared behaviour.

**What moves each part.** An extra bone is moved in one of two ways: by a
**driver**, a small computed motion declared in the manifest, or by a
**spring**, VRM's spring bones, which make a part swing after the body.
Often both: a driver beats the wing, and a spring bends its tip.

| Figure | Extra bones | Driven | Springs |
|---|---|---|---|
| Bee | Four wings of one bone each, two feelers of three, a stinger of one | Wings beat while flying and buzz in a tag; feelers twitch on surprise | Feelers |
| Axolotl | Six gills of two bones each, a tail of four | Gills flare; the tail swishes as it walks | Gills and the tail's last three bones |
| Butterfly | Four wings of two bones each, two feelers of three | Wings fold, spread and beat slowly; the body bobs while it hovers | Feelers, and later the wings' outer bones within a hinge limit |

That is 30 bones for the bee, 35 for the axolotl and 33 for the
butterfly, well under the budget of 75 in [rendering](rendering.md).
VRM's springs turn every joint of a chain but the last, so a chain's tip
bone swings only if an end node follows it. See
[standards](standards.md).

## How extra parts are animated

VRM Animation clips carry only the humanoid bones, the expressions and
the gaze. The VRM Add-on for Blender exports exactly those to a `.vrma`
file, so a wing's movement cannot be in such a clip. There are three ways
to move the parts:

| Way | How | Gains | Costs |
|---|---|---|---|
| Drivers and springs | The manifest declares a few computed motions per part, such as a beat or an opening between two angles, each set by a number. Tags, states and walking set the numbers | Small; reacts to speed and to the voice; nothing to author in Blender; deterministic | Only the motions a driver can describe |
| Part tracks | A plain glTF clip with the same name as the `.vrma`, holding only the extra bones. Blender's own glTF exporter writes actions on any bone, and the VRM Add-on can write them into the `.vrm` itself | Any motion an animator can make | Two formats per clip; a clip of one figure does not fit another |
| Custom expressions | A VRM custom expression, such as `wingsOpen`, read by our code as a part's position | Rides inside the `.vrma` | Bends what VRM's expressions mean; other VRM software would not understand it |

**Recommended: drivers and springs in the first release, part tracks
later** where an authored part motion is wanted. Waving, beating, folding
and swishing are all simple motions, and they must follow the speed of
walking and the moment in speech, which a fixed clip cannot. This is a
change to the decided answer that keeps the parts'
movements "as ordinary animations in the same file": that route stays
open, as part tracks, but is not needed first. The drivers, such as the
butterfly's wing beat, are built now, in the S7 Figure package, together
with the first figures.

**How a driver works out its angles.**

- **A beat driver's angle,** in degrees, for each bone is the driver's
  value × (the centre + the amplitude × the cosine of the beat). The beat
  is 2π × the rate × the time in seconds, less the bone's `lag` times its
  place in the list. The `lag` is in radians for each further bone. A left
  and a right twin (`wing-fore.L.1`, `wing-fore.R.1`) share one place in a
  per-bone list, such as the amplitudes or the lags.
- **`follow.lag` is a fraction of one beat,** so 0.25 trails the beat by a
  quarter of its cycle.
- **Several drivers on one bone** turn it one after the other, in the
  order the manifest lists them, each turn laid on the bone's rest
  rotation, so the angles add up for the same axis.
- **A driver does not skip a bone that a spring owns.** Nothing special
  is done now, since no first figure has a bone with both.

**A driver in the manifest,** shortened:

```toml
[[driver]]
name = "wings-open"         # a number from 0 to 1, set by tags and states
kind = "between"            # turns each bone between two angles
bones = ["wing-fore.L.1", "wing-fore.R.1", "wing-hind.L.1", "wing-hind.R.1"]
axis = "y"                  # mirrored for the .R side
from = -80                  # degrees: folded upright
to = 10                     # spread wide
rest = 0.3

[[driver]]
name = "wing-beat"
kind = "beat"               # swings back and forth around the pose
bones = ["wing-fore.L.1", "wing-fore.R.1", "wing-hind.L.1", "wing-hind.R.1"]
axis = "y"
amplitude = 25              # degrees
rate = 2.0                  # beats a second at rest, faster when flying
```

A tag sets a driver like this:

```toml
[[tag]]
name = "spread-wings"
does = "Spreads its wings wide"
when = "Showing off, or something is wonderful"
kind = "part"               # sets drivers for a while
set = { wings-open = 1.0 }
hold = 2.0                  # seconds
```

`part` is a new tag kind, beside expression, gesture and reaction in
[character control](../voice/character-control.md).

## Meshes and materials

- **One skinned mesh, and one more for see-through parts** such as wings,
  as built, in up to three parts with their own material: the body, the
  face, and the see-through parts. A prop, such as a light
  bulb, is a small mesh on a `prop-` bone, hidden until a reaction shows
  it.
- **The materials are plain glTF materials with soft shading,** as
  built. A style added later may use MToon, VRM's toon material, which
  three-vrm draws: a lit colour and a shade colour with a soft or hard
  edge between them, a rim light, and an outline. MToon's matcap and
  moving textures are left out. A style is a light and a pass over the
  picture in [rendering](rendering.md), so the figure's file stays plain
  VRM and the VRM Add-on writes it.
- **Vertex colours are not used:** MToon ignores them.
- **Textures are at most 1024 by 1024,** in PNG inside the file at first.

## The face

A chibi's face does most of its acting. There are three ways to move it:

| Way | How | Gains | Costs |
|---|---|---|---|
| Shapes | Each expression and mouth shape is a shape key in Blender, a morph target in the file | Smooth in-betweens; the mouth opens by any amount, as loudness needs; VRM's usual way; imported figures have them | Each shape is made by hand; crisp drawn lines bend when shapes mix |
| Swapped pictures | Eyes and mouths are drawings in one texture, and an expression moves the texture to another drawing, through VRM's texture transform | Crisp drawn eyes and mouths; cheap; typical of chibi faces | Whole steps only, so the loudness mouth has three or four openings; a texture move shifts every texture of its material, so the eyes and the mouth each need a material of their own |
| Bones in the face | Eyelids, brows and a jaw are bones | Clips can move them | VRM's expressions cannot move bones, so the tags would need a route of our own, and imported figures would behave differently |

**Recommended: shapes,** as built. Swapped pictures for the eyes would
cost a material and a draw call each, and are not used. Bones in the face
are not used.

**Expressions use VRM's presets and overrides:** a closed-eye expression
blocks blinking, and a laugh damps the speaking mouth. See
[animation](animation.md).

## Options, applied at load

An option changes colours, textures, or which parts are shown, as in
[character control](../voice/character-control.md). It is applied once
when the figure is loaded, never per frame.

**A choice may also set a shape of the body.** The kinds of bee, as
built, differ in build: a honey bee is slim and a bumblebee is round. That is a
shape key held at a fixed weight, not another skeleton, so every clip
still fits. A butterfly's wing outline, such as a swallowtail's tails, is
cut out of the pattern's texture, so it needs no shape.

**Colours.** Since vertex colours are not used, there are three ways:

| Way | How | Gains | Costs |
|---|---|---|---|
| A material per region | The body, the gills and the belly each have their own material, and a choice sets each one's colours | Plain VRM; the add-on writes it | A draw call per region, two with outlines |
| A mask | One small texture marks up to four regions in its colour channels; the material tints each region with the choice's colour | One material; any colour | An addition of ours; an imported figure does not have it |
| A texture per choice | Each choice has its own painted texture | Anything a painter can do; standard glTF | Made by hand for each choice; colours fixed when the figure is built |

**Kept: a texture per choice,** as built, for the axolotl's colours, the
bee's kinds and the butterfly's wing patterns. Each colour, kind or
pattern is one small painted texture, so there is no mask and no shader of
our own. Parts are shown or hidden for an accessory, such as the bee's.
Only the chosen texture is loaded.

- **Every colour's textures are in the package,** and the first choice's in
  the model too. With the still pictures the packages are 2.1 MB (axolotl),
  2.2 MB (bee) and 6.6 MB (butterfly).
- **The chosen texture takes the place of the model's own,** which is freed.
  So a figure uses the same memory in every colour.
- **When the choice changes while the figure shows,** it goes on the figure
  as it stands, and what the figure does goes on. The last choice wins.

```toml
[[option]]
name = "colour"
label = "Colour"

[[option.choice]]
name = "gold"
label = "Gold"
textures = { body = "textures/body-gold.png", face = "textures/face-gold.png" }
preview = "previews/colour-gold.webp"
```

glTF has a standard for choices of materials, `KHR_materials_variants`,
which Blender's glTF exporter writes. It covers whole materials only, not
colours set freely, and the VRM Add-on does not write it (version 4.10.5
has no code for it), so it is not used.

**How a person's choice is kept,** in the assistant's configuration on
the server:

```toml
[figure]
id = "axolotl"
options = { colour = "gold" }
```

- **Choices are kept by name,** like tags, and the names stay stable
  across a figure's versions.
- **An unknown or missing choice falls back** to the option's first
  choice, and nothing fails.
- **A still picture for each choice** comes with the figure, in its package
  (decision 2728): the whole figure on a see-through background. A device that
  cannot draw the figure cannot make one itself.

## Loading, keeping and versions

**The package travels as one file:** a zip archive, stored without
compression, since the model and the pictures inside are compressed
already. It is kept by the hash of that file, as in
[character control](../voice/character-control.md).

- **The hash is SHA-256** of the zip file, written in lower-case hex.
- **A package is at most 50 MB.** The device refuses a fetched package
  over it, and the server does not serve one over it.
- **The three figures that ship with the project are built into the
  server program,** and the server keeps their catalog in memory, made
  again at each start. The figures a household added stand beside them in
  the catalog. See [custom figures](custom-figures.md).
- **The client app ships no figures.** It fetches each figure once from
  the server, by its hash, and keeps it. The core keeps a path for
  shipped figures, and the app passes none (decision 1413). The
  package's "a shipped figure is used without a fetch" is met by that
  core path and the server's live test; until a figure is fetched, a
  first start, or a device that cannot reach home, shows the figure's
  still picture or the plain ring.
- **The web app fetches and keeps them the same way,** in the browser's
  storage next to its saved copy.
- **Every device is told its assistants' figures,** whatever its
  capabilities, whether or not it shows the character.
- **When an admin creates, changes or removes an assistant, or changes
  which devices it is on, the connected devices it touches are told
  again at once,** each with its full list of
  `figure_files.assistant_figures`. The device replaces what it kept: an assistant
  missing from the message loses its row.

**Loading, in order:**

1. The server tells the device which figure the assistant has: its id,
   version, hash and the person's choices.
2. The device looks for that hash in its store. If it is missing, it
   fetches the package from the server and checks the hash. Meanwhile it
   shows the figure kept before, or its still picture or the plain ring.
3. It reads the manifest. A manifest format newer than the device knows
   is refused, and the kept figure stays.
4. It reads the VRM file and checks it against this device's budget.
5. It applies the choices, and hands the figure view only the textures
   and parts that are needed.
6. It builds the skeleton and the springs, and reads every clip. Clips
   are small, so they are not loaded lazily.
7. The figure view loads the `.vrm` with three-vrm and draws. Until the
   first frame, the still picture is shown.

**What a device keeps:**

- The packages of the assistants it shows.
- One earlier version of each, so that a failed new version falls back:
  for each figure an assistant shows, the package in use now and the
  most recently used (`last_used_at_ms`) other package of that figure,
  whatever its age. Still older versions of that figure are removed.
- Anything else is removed after 30 days without use.
- A package being downloaded or written is never removed.

The store has no size limit. The 30-day rule and the earlier-version
rule keep it small. The limit of 50 MB per package stays.

**Versions.** The rules of
[character control](../voice/character-control.md) hold: the manifest
format is one whole number, unknown fields are ignored, and a figure has
its own version. The device's "Character" capability says which manifest
format its app knows, so the server does not offer a figure it
cannot draw.

## How a figure is made

**In the repository:**

```text
figures/
  axolotl/
    axolotl.blend        the model, its shapes and every clip as an action
    figure.toml          the manifest, written by hand
    textures/            the painted texture of each choice
    previews/            the still picture of each choice, made by a script
    LICENCE              CC BY-SA 4.0
    package/             the built package, committed
```

**The steps:**

1. **Model** the figure in Blender from the chosen rough picture, as in
   [assistant visuals](../../visual/assistant-visuals.md): an agent
   builds it through Blender's Python interface from the kit's simple
   parts, and the owner checks it. It gets the humanoid
   bones, the extra bones by the naming rule, the shape keys, the
   springs and the MToon materials, through the VRM Add-on.
2. **Animate** each clip as a Blender action on the humanoid bones and the
   expressions. Part motion is written as drivers in the manifest.
3. **Build** with one command, which runs Blender without its window and a
   script from the repository. It exports the model with the VRM Add-on
   and each action as a `.vrma` file. The result is packed, and a second
   script draws the still picture of each choice from the package and
   packs it again.
4. **Check** the package with the check tool below.
5. **Review** the contact sheet: every tag, state and choice drawn in one
   picture.

The built package is committed, so that building the apps does not need
Blender. CI runs only the check tool.

**The packages that come with the figures hold just the figures:** the
first kind of each, with no accessory, so the pink axolotl, the bee
without its crown and flower, and the butterfly, in their own colours, as
the build scripts make them when no choice is given. The accessory shapes
are cut out of the packed files, not hidden; hiding at load stays the way
for the options a file does hold, such as the bee's kinds. The textures of
every colour, kind and pattern are in the package beside the model.

**Packing.** A small tool in the `figure` crate, `figure-pack`, packs a
built figure folder with its manifest and the textures and still pictures
of its choices into a stored zip. A picture that the manifest names and
that is missing is an error; a choice without a picture is a warning. The
Blender build calls it as its last step later; until then it is run by
hand after the build.

**The still pictures** are in the package, one for each choice, named by
the choice's `preview`:

- **The look:** the whole figure in its idle pose, smiling, turned
  slightly to the side, on a see-through ground.
- **They are drawn with the renderer of the live figure,** with its light
  and its framing, so a picture stands as large as the live figure: 640 by
  640 pixels, in WebP, under 30 KB each.
- **They are read without WebGL,** and without reading the model.
- **An unknown or missing choice,** or one without a picture, shows the
  picture of the first choice.

**`LICENCE`.** The packages lack it for now, since the figure folders hold
none. A `LICENCE` file (CC BY-SA 4.0) is added to each figure folder and
packed in a small pull request.

**The three first figures** are made in the order of
[the build](README.md): the axolotl, then the bee, then the butterfly.

## The check tool

One tool, `figure-check`, in the `figure` crate. It is run by hand while
a figure is made, in CI for the project's figures, and by the server when
a person imports a figure. An error refuses the figure; a warning is
shown and the figure is used.

| Area | Errors | Warnings |
|---|---|---|
| Package | The manifest does not read, or its format is unknown; a file it names is missing; the package is over the size limit | |
| Licence | Our figure's VRM meta and its LICENCE file disagree | An imported figure's terms do not allow commercial use |
| Bones | A required humanoid bone is missing; an extra bone hangs from nothing; a spring chain shares a joint or names a missing collider | An extra bone does not follow the naming rule; the rest pose is not a T-pose within 5 degrees |
| Budget | | Over the budget in [rendering](rendering.md). When a figure is so heavy that it is refused is set after a test on the oldest tablet here. Models from VRoid Studio have 15,000 to 40,000 triangles |
| Face | A preset that a tag or state names is missing; there is no `aa` shape for the mouth; there is no blink | A closed-eye expression does not block blinking; an expression that uses the mouth does not damp it |
| Clips | A clip the manifest names is missing or is not VRM Animation 1.0; a clip moves a bone the figure does not have | A looping clip does not end where it starts |
| Tags | A tag breaks a [rule for tags](figure-format.md#what-it-can-do-the-tags), such as a missing or long text, or a name used twice; a name reuses a system tag; something it plays is not there; a tag needs a part the figure does not have and has no fallback | More than 20 tags are switched on, as all are in a new file; a common tag's meaning is used under another name |
| States | There is no `idle`, or its clip is missing | A state that is used has no clip, and so shows `idle` |
| Drivers and options | A driver or a choice names a missing bone, material, texture or part | A choice has no still picture |
| Movement | | Sampled at ten moments of every clip and at the ends of every driver: an arm or a wing passes through the head or the body, using the springs' colliders as the body's shape; a foot is more than a centimetre off the floor in a standing clip; the figure leaves its declared bounds |

The movement checks are rough on purpose. They catch a wing through the
head, not a fold of cloth.

## Verified and assumed

Verified on 29 November 2026, from the VRM specification in
vrm-c/vrm-specification and the VRM Add-on's own documentation:

- VRM's humanoid requires 15 bones; chest, upperChest, neck, shoulders,
  eyes, jaw, toes and fingers are optional. upperChest needs chest. Other
  nodes may sit between humanoid bones.
- VRM 1.0 models face +Z; VRM 0.x faced the other way. From vrm.dev.
- VRM Animation (`VRMC_vrm_animation`, marked complete) maps humanoid
  bones, preset and custom expressions, and a look-at node. An
  expression's weight is the x of its node's translation. Only the hips
  may move; no bone may scale; the humanoid's rest pose in the file is
  the T-pose. A rate of 30 frames a second and straight interpolation are
  suggested. It defines nothing for other nodes.
- The VRM Add-on for Blender exports to `.vrma` the rotations of humanoid
  bones, the movement of the hips, the values of expressions, and the
  position of the look-at target. Its Japanese page says look-at is not
  exported yet; the English one, newer, lists it.
- VRM expressions bind shapes, colours of materials, and the scale and
  offset of textures. They cannot move bones or swap a texture. A texture
  transform applies to every texture of its material that uses the UVs.
  An expression can be binary, and can block or damp blinking, gaze and
  the mouth.
- Spring bones: chains of joints, each with stiffness, gravity, drag and
  a radius; colliders are spheres and capsules, in groups; a chain may be
  simulated relative to a centre node. The algorithm in the specification
  is not normative. `VRMC_springBone_extended_collider` adds planes and
  shapes that keep joints inside, and `VRMC_springBone_limit` adds cone,
  hinge and spherical limits; both are marked complete.
- MToon 1.0 ignores vertex colours.
- Blender's glTF exporter writes `KHR_materials_variants` and exports
  actions on pose bones as glTF animations. From Blender's manual.
- The gltf crate keeps unknown extensions as raw JSON with its
  `extensions` feature. Used on the exported figures, 29 November 2026.
- The VRM Add-on 4.10.5 exports the bee, the axolotl and the butterfly,
  and their clips, into files that pass the Khronos glTF Validator and
  load in three-vrm. See [standards](standards.md).

Assumed:

- That the VRM Add-on writes hinge limits and MToon materials that
  three-vrm and our reader accept as they are. Its spring bones were checked: three-vrm
  and the `gltf` crate read them. See [standards](standards.md).
- That the three figures stay well under 10 MB each with their
  textures. Without them the `.vrm` files were 2.4 to 3.0 MB on 29
  November 2026, mostly morph targets stored in full.
- That Blender runs without its window on the development machine, to
  build packages.

## Open questions

None at the moment.
