# Figures

The assistant's characters, built by script in Blender. Each figure is a
Python file that describes its parts in the units of the concept kit
(`docs/design/visual/examples/chibi-kit.js`); the shared library in
`common/` turns that into a rigged, skinned model with expressions and
clips, checks it, draws review pictures and exports it.

The design is in `docs/design/technical/figure/` (the figure framework)
and `docs/design/technical/voice/character-control.md` (the package and
its manifest). Both are proposals; where this folder differs from them it
says so below.

## What is where

```text
figures/
  README.md          this file
  common/            the shared library (Python, bpy)
    geom.py          kit units, Part, surfaces: ellipsoid, lathe, tube, ring, wing sheet
    face.py          the painted-on face: eyes, mouth, tongue, highlights, blush, as shape keys
    rig.py           bones, the naming rule, the VRM humanoid map, posing by axis and angle
    skin.py          weights from geometry: rigid parts and soft chains
    materials.py     plain materials named by role; set_texture for a painted texture with alpha
    texture.py       textures painted with numpy: outline and line distance fields, ramps, discs, noise, PNG
    anim.py          clips baked from pose functions into actions
    validate.py      skeleton, weights and clipping checks
    render.py        review sheets (EEVEE, montage with numpy)
    export.py        VRM 1.0 and VRM Animation export with the VRM Add-on (springs, colliders, faces of clips)
    gltfpost.py      fixes to the exported files, standard library only: part tracks into the .vrm, unused UVs, repacking
    pipeline.py      the steps: build, validate, render, export
  bee/
    build.py         the bee: proportions, parts, kinds, accessories, poses, clips, limits
    figure.toml      the bee's manifest (draft)
  axolotl/
    build.py         the axolotl: proportions, parts, colour presets, face, poses, clips, limits
    figure.toml      the axolotl's manifest (draft)
  butterfly/
    build.py         the butterfly: proportions, wings on hinges, patterns, face with lashes, poses, clips, limits
    wings.py         wing outlines, the UV layout and the ten pattern painters (one texture each)
    figure.toml      the butterfly's manifest (draft)
  out/               generated, not in git (see .gitignore)
    bee/bee.blend    the built model, every part and clip
    bee/bee.vrm      the model, VRM 1.0, with the part tracks of every clip as glTF animations
    bee/clips/*.vrma each clip as VRM Animation: humanoid bones and the clip's face
    bee/bee.glb      only with --debug-glb: every clip on every bone, plain glTF, for review
    bee/review/*.png review sheets
    bee/validation.txt, validation.json, export.json, summary.json
```

## Build

Blender 5.3 with the VRM Add-on (the `vrm` extension, 4.10.5 or newer):

```sh
blender --command extension install vrm          # once
blender --background --factory-startup --python figures/bee/build.py -- \
    --kind own --accessory none --out figures/out/bee
```

That runs every step. Choose steps with `--steps build,validate,render,export`;
a step without `build` opens `out/bee/bee.blend` instead. Other options:

| Option | Does |
|---|---|
| `--kind`, `--accessory` | The choice shown in the saved `.blend` (the default kind and no accessory). The export always holds every choice |
| `--validate-kinds own,honey` | Check only these kinds (all seven by default) |
| `--only turnaround,kinds` | Render only these sheets: turnaround, kinds, accessories, expressions, stress, clips, wire |
| `--quick` | Fewer stress views |
| `--scale 0.6` | Render tiles smaller, for quick looks while iterating |
| `--debug-glb` | Also write `<id>.glb`, every clip on every bone as plain glTF, for review. Nothing reads it |

Times on the development machine: build 1 s, validation of all seven kinds
about 85 s (2,394 poses), all renders about 15 minutes, export a few seconds.

## Conventions

**Units and axes.** Parts are written in kit units: x to the figure's
left, y up, z out of the face, the floor at y = 0, a head of radius about
1. `geom.K()` turns a kit point into Blender space: metres (one kit unit
is 0.3 m, so the bee stands about 0.85 m tall with its feelers), z up,
the figure facing -Y, which is +Z in glTF and VRM 1.0.

**Bones.** Humanoid bones carry the name of their VRM humanoid bone in
camelCase with Blender's side suffix: `hips`, `spine`, `chest`, `neck`,
`head`, `shoulder.L`, `upperArm.L`, `lowerArm.L`, `hand.L`, `upperLeg.L`,
`lowerLeg.L`, `foot.L` and the `.R` twins: 19 bones, as figure-data.md
proposes. Extra bones follow figure-data.md: lower-case words joined by
hyphens, the kind of part first, then the side, then the place in a chain
counted from the root: `wing-fore.L.1`, `wing-hind.R.1`, `feeler.L.1` to
`feeler.L.3`, `stinger.1`. Feelers hang from `head`, wings from `chest`,
the stinger from `hips`. `stinger` is not a kind the framework knows, so
the validator warns; that is on purpose: a stinger is stiff and should get
no shared behaviour, while naming it `tail` or `abdomen` would give it a
tail's swish or an abdomen's spring. `rig.EXTRA_NAME` is the rule as a regular
expression; the validator checks it.

**Rest pose and rolls.** T-pose, arms along +-X, legs straight down. A
bone along an arm has its local Z up; every other bone has its local Z
forwards (-Y), except where a part sets its own: a wing's local Z runs
along its chord, so a turn about the wing bone's z sweeps it back (+) or
forwards (-). Rolls mirror between `.L` and `.R`.

**Poses.** A pose is `{bone: [(axis, degrees), ...]}` with axes in the
figure's rest space (Blender's): `x` pitches a bone forwards (a nod), `z`
turns the face to the figure's left, `y` tilts the head to the figure's
left; for the left arm `y` lowers it and `-z` swings it forwards. A key
with `.LR` sets both sides, the right one mirrored (`y` and `z` change
sign). Clips are functions of t from 0 to 1 that return a pose, baked to
every frame at 30 a second.

**Parts and meshes.** Each part that moves on its own is its own object
in the `.blend`, with a custom property `part`, the `group` it belongs to
(`always`, or an option group such as `stripes-two`, `wings-clear`,
`acc-crown`), and `bone` if it follows one bone. For export, the parts of
each group are joined: `bee` (everything always shown, one skinned mesh)
and one mesh per option group, named after it.

**Materials** are plain Principled materials named by role, 13 for the
bee: `body` (head, body, arms, ruff), `stripe` (and the stinger), `tail`,
`limb` (hands, legs, feet, feelers), `face-patch`, `face-dark`,
`face-light`, `tongue`, `blush`, `wing`, `wing-vein`, `accessory-pink`
and `accessory-gold`. Parts that always share a colour share a material.
No style is baked in. Options change these colours by name.

**Expressions** are shape keys named after the VRM presets: `happy`,
`angry`, `sad`, `relaxed`, `surprised`, `aa`, `ih`, `ou`, `ee`, `oh`,
`blinkLeft`, `blinkRight`, `lookUp`, `lookDown`, `lookLeft`, `lookRight`;
VRM's `blink` binds both blink keys, `neutral` binds none. Closed-eye
expressions (happy, relaxed) block blinking; mood expressions blend the
speaking mouth. Each `body-*` shape key becomes a custom VRM expression
named in camelCase (`bodySlim`, `bodyRound`) that binds every mesh the
shape moves, so a choice sets it by name.

**Gaze** is VRM look-at by expression, not by eye bones. The eyes are
painted on the head: a bone would turn them about a point inside the head
and lift them off its surface, or sink them in. The look shapes move each
eye over the surface instead, re-projected onto it, so they stay painted
on. `face.py` builds every face shape the same way. The look-at origin
(`offsetFromHeadBone`, in the head's glTF axes) is the point between the
eyes' centres on the head, worked out from `FACE` at export.

**Body shapes.** The kinds differ in body proportions by two shape keys on
the body and everything lying on it: `body-slim` (honey bee, and partly
the carpenter, orchid and blue-banded bees) and `body-round` (the two
bumblebees, fatter in front than behind). The skeleton never changes.

## The exported files

What a figure's files hold, and how a reader uses them. All of it is
standard; nothing needs Python or Blender to read.

- **`<id>.vrm`** (VRM 1.0): the model, humanoid map, expressions, look-at
  and meta in `VRMC_vrm`; the springs in `VRMC_springBone`; morph targets as
  sparse accessors (about half the size; UniVRM 0.115 and older cannot read
  them). The **part tracks** of every clip are glTF animations named after
  the clip, with channels on the extra bones only (wings, feelers, gills,
  tail, stinger): a rotation for each, and a translation or scale only if
  it moves. No humanoid bone is animated there. They start at 0 and last
  as long as the `.vrma` of the same name. (The VRM Add-on's own option to
  write animations writes every bone and starts at 1/30 s, so
  `gltfpost.copy_part_tracks` copies the extra bones' channels in from a
  plain glTF export instead.)
- **`clips/<clip>.vrma`** (VRM Animation 1.0): the humanoid bones and the
  hips' movement, and the **face** that belongs to the clip, from the
  figure's `CLIP_FACE`: expressions such as `blink`, `aa` or `happy` as
  expression tracks, and the gaze (`lookUp` and the rest) as the lookAt
  node's rotation, as the specification defines it (+Z ahead, yaw about Y,
  pitch about X). The VRM Add-on 4.10.5 writes a moving target instead,
  which three-vrm rejects; `gltfpost.add_look_at_track` writes the rotation.
- **Springs.** Each chain in `SPRINGS` (default: the feelers) gets an end
  node at its tip, a bone named `<kind>.<side>.end` (`feeler.L.end`,
  `tail.end`) a quarter of the last bone's length beyond it, added at
  export. VRM never turns a chain's last joint, so with the end node the
  last real bone swings too. Every spring's centre is `hips`. Two colliders,
  each in its own collider group used by every spring: a sphere in the head
  (the head's smallest radius) on `head`, and a capsule on `spine` from the
  hips to the neck (radius `BODY_COLLIDER_RADIUS`, 0.45 kit units); a
  figure may give its own `COLLIDERS`. Each is shrunk, if needed, so that no
  spring joint lies inside it at rest (`export.json` reports the radii).
- **Bone and node counts.** The `.blend` and the validator see the bones
  that `bones()` makes. The `.vrm` adds the end nodes: the bee has 30
  bones and 2 end nodes, the axolotl 35 and 7, the butterfly 33 and 2. The
  end nodes deform nothing, but the VRM Add-on makes every bone a spring
  names a skin joint, so the skin lists them too (32, 42 and 35 joints).
- **Nothing of the build machine** is in the files: the export removes the
  texture path from material extras and reports any absolute path it still
  finds (`absolute_paths` in `export.json`). UV sets that no texture uses
  are dropped, and unused data repacked.

## Axes in the manifest

Drivers and joint limits in `figure.toml` name their axes in the files'
terms, so a reader needs no Blender:

- **Extra bones** turn about an axis in the node's own local axes, as the
  node's rest rotation in the `.vrm` gives them, multiplied after that rest
  rotation. An axis is a letter (`"z"`: the node's own z), a vector
  `[x, y, z]` in those axes, or a table of vectors by bone when the bones of
  one driver differ (`{ "wing-fore.L.1" = [...], "wing-hind.L.1" = [...] }`).
  The poses in `build.py` turn extra bones about the figure's rest-space
  axes, so most of these are vectors; `export.json` lists them for every
  extra bone (`manifest_axes`: the rest-space `x`, `y`, `z` and the bone's
  own `lx`, `ly`, `lz`, each in node axes). Regenerate them when bones move.
- **Humanoid bones** use VRM's normalised frame: each bone at rest has no
  rotation, x points to the figure's left, y up, z forward. `x` pitches a
  bone forward (a nod), `y` turns the face to the figure's left or swings a
  left arm back, `z` tilts the head to the figure's right or raises a left
  arm. (From the poses' Blender axes: x stays x, z becomes y, y becomes -z.)
- **Degrees from the rest pose; values for the left side.** The `.R` twin
  turns by the same degrees about the axis with its y and z negated (for a
  letter: `x` keeps its sign, `y` and `z` change it).
- Limits on extra bones are lists of `{ axis, range }`.

## The clipping check

`common/validate.py` checks three things and writes
`out/<id>/validation.txt`:

1. **Skeleton:** the required VRM humanoid bones, their humanoid parent
   chain, one root (`hips`), the T-pose within 5 degrees, the naming rule
   and where each kind of extra bone hangs, and mirrored rolls.
2. **Weights:** every vertex weighted, weights summing to 1, at most four
   bones, rigid parts 100 % on their bone.
3. **Clipping:** for every kind, with every accessory shown, the deformed
   meshes are tested triangle against triangle (BVH overlap) in the rest
   pose, in each stress pose (`STRESS` in build.py) and in every second
   frame of every clip. Pairs that are meant to touch are listed in
   `ALLOW`: anywhere (a stripe on the body), or only near a joint, such as
   an arm where it enters the body. Outside its joint, a joined pair may
   still graze (sink less than 0.025 kit units, about 7 mm), such as an
   upper arm lying against a round belly. Hidden contacts, where both
   triangles lie inside a third closed part, do not count.

The joint limits in `LIMITS` (and in `figure.toml`) are the ends of the
stress poses that pass for all seven kinds. The renders in
`review/stress.png` are for checking by eye; a passing check is not
enough.

## Making another figure

Copy the shape of `bee/build.py`. A figure module gives `ID`, `NAME`,
`bones()`, `build_parts()`, `skin_rules()`, `KINDS` and `ACCESSORIES`
(or other option lists in the same form), `FIXED_COLOURS`, `ALPHA`,
`DOUBLE_SIDED`, `CLIPS` (with a `stand` clip), `STRESS`, `ALLOW`,
`LIMITS`, `apply_option_shapes()`, and `HEAD_C` / `HEAD_R` for the face
and the look-at offset. Then call `common.pipeline.main(module)`.

Useful pieces:

- `geom.tube()` for anything round along a path (limbs, feelers, gills,
  tails), `geom.lathe()` for bodies, `geom.ellipsoid()`,
  `geom.torus_ring()`, and `geom.sheet()` with `geom.inset()`,
  `geom.strip()` and `geom.ribbon()` for flat parts with a rim and veins.
- `face.build_face()` for the whole face on an ellipsoid head, with
  `FaceSpec` for its size and place, and `face.angular_patch()` for a
  patch of another colour on the head.
- `skin.chain()` through `skin_rules()` for limbs and chains, or a `bone`
  in the part's info for rigid parts.
- `rig.mirrored()` to write only the left side.
- A head that is not an ellipsoid: `geom.superquadric_gauge()` (or any
  gauge function) with `geom.star_surface()` for the mesh and
  `face.GaugeHead` for the face, which then lies on the same surface.
- `geom.sweep()` for a shape swept along a path with its own cross-section
  and an upright frame, such as a flattened tail or a fin along it.
- `face.build_face(eye_fn=, mouth_fn=, highlight_fn=)` for a figure's own
  eye and mouth shapes; `FaceSpec(rim=)` for a pale ring round each eye
  (material `rim`), `blush_at`, `blush_r`, `blush_sy` to place the blush,
  and `mats["mouth"]` to colour the mouth apart from the eyes.
- Optional figure attributes read by the pipeline: `VALIDATE_KINDS` (kinds
  that differ only in colour need one pass), `KINDS_SHEET` and
  `KINDS_COLUMNS` (the name and width of the kinds sheet), `CLIP_FACE`
  (the face that belongs to a clip: written into its `.vrma` and drawn on
  its contact sheet), `RENDER_FULL` and
  `RENDER_HEAD` (camera framing), `RENDER_SHADOW_JITTER` (smoother soft
  shadows, slower), `SPRINGS` (the VRM spring chains; the default is
  the bee's feelers), and `COLLIDERS` or `BODY_COLLIDER_RADIUS` (the
  springs' colliders). The accessories sheet is skipped when there is only
  one accessory.

Expected extensions: a tail or gill chain is a `tube` weighted with
`chain`; patterned wings take a UV map (`Part.add(..., uvs=...)`, made
into the UV map "UVMap") and a texture per choice (`textures = {material:
png}` in a kind, optionally `cutout = {material: threshold}` for a hard
alpha edge); `geom.filled_sheet` fills the union of several outlines
evenly, so one wing mesh serves every outline cut out of the textures (see
the butterfly); a figure whose head is not an ellipsoid needs its own
`HeadSurface`. Bones that turn about their own hinge use the local axes
`lx`, `ly`, `lz` in a pose (they mirror like x, y, z).

## Proportions and the arm range

The bee follows the concept, changed where the concept could not move:
the head is 6 % smaller and sits higher, on a short visible neck; the body
tapers above a low round belly; the shoulders sit just outside the narrow
chest, a little higher; the arms are about 15 % longer. With that, on all
seven kinds and with no clipping:

| Gesture | Pose (left side terms; see Poses above) |
|---|---|
| Arms resting at the sides | upper arm 56 degrees below level (about 34 from straight down) |
| A raised hand waving | upper arm 40 degrees above level, hand beside the head |
| Hand at the chin (`think`) | shoulder forward 20, upper arm up 30 and forward 40, elbow bent 80 |
| Pointing forward / to the side | upper arm 90 forward / level to the side |
| Both hands held together in front | shoulders forward 30, upper arms forward 76, elbows 40 |
| Arms up | 50 degrees above level |
| Head tilt | 20 degrees each way (head 15, neck 5) |

`review/gestures.png` shows them larger than the stress sheet.

## Known limits

- **The arms cannot go above the head** or cross over the belly; a hand
  reaches the side of the chin, not the middle of the face. These are in
  `LIMITS`.
- **Kinds keep one head and one size of limbs.** The concept's honey bee
  has a slightly smaller head and the bumblebees thicker arms; here only
  the body and the wings change.
- **Budgets.** One kind with no accessory is about 10,200 triangles (the
  proposed budget in rendering.md is 10,000); the file with every option
  holds about 22,000, of which only one kind's parts are drawn. 30 bones (and 2 end nodes in the `.vrm`).
  13 materials and 16 meshes (the figure and one per option group),
  against rendering.md's three materials. A mask version, as
  figure-data.md proposes, would get to three (body, face, wings); see
  below.

## Towards three materials

What a mask-based bee would take:

1. **UVs.** `geom` makes UVs when a part brings them (`Part.add(uvs=)`);
   the bee's surfaces would give theirs: height along the body, angle
   round it, along each limb.
2. **A body mask** of 256 by 256 or less, painted from the same numbers
   the stripe sets use now: one channel each for stripe, tail, limb and
   face patch, the rest is body. Each stripe set becomes a mask texture
   instead of a mesh, so five meshes go and the stripe triangles too
   (about 4,000 in the file). The ruff, the stinger and the accessories
   stay meshes, coloured from the same material through the mask or a
   small palette strip in the same texture.
3. **The face** as the second material: dark, light, tongue and blush in
   one small palette texture, with the face's UVs pointing into it; the
   blush needs alpha, so it either moves into the body mask as a soft
   tint or stays a separate see-through material.
4. **The wings** as the third: pane and veins in one texture with alpha,
   the rim and veins drawn instead of modelled. Wing sets could then be
   one mesh with three cut-outs, or stay three meshes.
5. **The renderer** tints each mask channel with the choice's colour. That
   is an addition of ours, not VRM or MToon, as figure-data.md says.

About a day for the bee in Blender, plus the mask shader in the renderer.

- **Body shapes are an addition.** character-control.md lets an option
  change colours, textures and shown parts only. The bee's kinds also set
  the custom expressions `bodySlim` / `bodyRound`; figure.toml marks this.
- **VRM Animation carries humanoid bones and the face only.** Wing, feeler
  and stinger motion of each clip is the clip's glTF animation in
  `bee.vrm` (part tracks), and described as drivers in figure.toml;
  `buzz.vrma` holds only the standing pose.

## The axolotl

```sh
blender --background --factory-startup --python figures/axolotl/build.py -- \
    --kind pink --out figures/out/axolotl
```

`--kind` picks one of the nine colour presets (pink, wild, gold, cyan, blue,
lavender, mint, albino, melanoid); presets change colours only, so the
validator checks one of them (`VALIDATE_KINDS`). The kinds sheet is
`review/colours.png`.

**Shape.** Like the bee after its second pass: the head (a superquadric,
`superquadric_gauge`, radii 1.10, 0.78, 0.88, squarer seen from above,
the face on a `GaugeHead`) sits a little high on a short neck; the body
tapers above a low belly (`BODY_TAPER`); the shoulders sit just outside
the narrow chest; the arms are thick and short (0.30 + 0.23 kit, radius
0.135) with soft mitten hands. Large dot eyes with two highlights, wide
set, and a short wide smile set low enough that it does not line up with
the far eye from three-quarter. Three gill stalks a side, each a tube with
five filaments above and below and a soft tip, two bones each. The tail is
a swept, slightly flattened body with a fin above and below that runs past
its tip; it rises off the floor in an upward curve and bends to the
figure's right, so it shows from the front three-quarter view. 9,950
triangles, 35 bones (19 humanoid, 12 gill, 4 tail; and 7 end nodes in the `.vrm`), 11 materials.

**Materials** are one per colour region, each a clean set of faces:
`body` (head, body, arms, hands, legs, feet, tail), `belly` (a patch on
the body), `gills` (stalks), `fringe` (filaments and tips), `fin`, `eye`,
`eye-rim` (a ring round each eye, pale on dark presets, body-coloured on
light ones), `mouth`, and fixed `eye-light`, `tongue`, `blush`. The five
tinted regions (body, belly, gills, fringe, fin) are what a colour mask
would hold; that is one more than a mask's four channels. The skin is
matte (`MATERIAL_INPUTS`: roughness 0.78, specular 0.25) and the pastel
presets are chosen so no channel clips under the review lights: a belly
one step lighter than its body, not near white.

**Arm range**, with no clipping (left side terms; `review/gestures.png`):

| Gesture | Pose |
|---|---|
| Arms resting at the sides | upper arm 60 below level (66 at the limit) |
| A raised hand waving | upper arm 34 up and 15 forward, forearm 19 further up; forearm wags 7 and the hand 18 each way, the forearm sways 8 front to back; the hand beside the lower cheek |
| Hand at the chin (`think`) | upper arm 100 forward, elbow bent up 75, hand against the jaw; head turned and tilted a little away |
| Pointing forward / to the side | upper arm 84 forward / 8 below level to the side |
| Both hands together in front | upper arms 100 forward and 10 up, elbows 45 inwards: hands meet before the chest |
| Arms up | 40 above level (a straight arm meets the head's rim beyond that) |
| Head | turn 40 (plus neck 15), tilt 12 (plus neck 4), down 18, up 12 |
| Gills | flare 30 forward and spread 22, lie back 24 |

**Limits of this figure.** The hand cannot rise above the head's lower
rim: the head is wide and flat, so a raised hand stays beside the cheek.
Hands meet in front of the chest, not low over the belly. Each gill and the
tail end in an end node, so with VRM springs both gill bones and the tail's
last bone swing.

## The butterfly

```sh
blender --background --factory-startup --python figures/butterfly/build.py -- \
    --kind own --out figures/out/butterfly
```

`--kind` picks one of ten wing patterns (own, monarch, morpho, swallowtail,
peacock, glasswing, emerald, emperor, sunset, orangetip). Each pattern is
one 1024 by 1024 texture for the `wing` material, painted by
`butterfly/wings.py` into `out/butterfly/textures/wing-<id>.png` when it is
missing or older than the script (`--repaint` forces it), plus the body's
colours. The patterns change no geometry, so the validator checks one
(`VALIDATE_KINDS`). Sheets of its own: `review/patterns.png` (every
pattern, three-quarter front and back) and `review/wings-back.png`.

**Wings.** Four thin sheets, two bones each (`wing-fore.L.1`, `.2` ...),
hanging from `chest`. One mesh per wing covers the union of every
pattern's outline (`geom.filled_sheet`); the pattern's own outline, tails
included, is cut out of the texture's alpha (a hard cut-out, glTF `MASK`;
the glasswing blends for its clear panes). Each wing lies in a plane
through its hinge, the fore wing tilted 38 degrees top-back so it clears
the head, the hind wing 15 degrees bottom-back so it clears the body and
the arms. The bones' local z is the fold hinge in that plane: `lz` -23
spreads the wings flat, +70 folds them upright and parallel over the back,
where an `lx` raise of 12 stands them up; the fore wing hangs nearer the
middle and further back, so it folds inside the hind wing. The outer bone
bends the outer half softly (`lz` within 15).

**Arm range**, with no clipping (left side terms; found by a search over
the arm's turns that keeps clear of the posed head and the body):

| Gesture | Pose |
|---|---|
| Arms resting at the sides | upper arm 62 below level, a little forward (70 at the limit) |
| A raised hand waving | shoulder up 12, upper arm 9 up, forearm 30 further up: the hand beside the cheek, half a head above the shoulder |
| Hand at the chin (`think`) | shoulder forward 23, upper arm 37 forward, elbow bent 84; head tipped 6 and turned 10 towards the hand |
| Pointing forward / to the side | upper arm 80 forward / 4 below level |
| Both hands together in front | upper arms 64 forward and 23 down, elbows 95 in: the hands meet before the belly |
| Stretch (wind-down) | upper arm 21 above level, straight, up and out |
| Head | turn 40 (plus neck 15), tilt 10 (plus neck 4), down 20, up 10 |

**Limits of this figure.** A hand cannot rise above the head's middle: the
arms are long for a chibi (0.66 kit from shoulder to wrist) but the head
is wider than their reach. The VRM Animation files carry the humanoid
part and the face; wing and feeler motion is each clip's glTF animation in
`butterfly.vrm` and declared as drivers in `figure.toml`. 9,476 triangles, 33 bones (19 humanoid, 8 wing,
6 feeler; and 2 end nodes in the `.vrm`), 10 materials, one texture per pattern.

## The review video

```sh
blender --background --factory-startup --python figures/bee/build.py -- \
    --steps build,video            # add --kind NAME for another colour, --keep-frames to keep the PNGs
```

The `video` step films the live rig for one kind (the first, unless `--kind`
says otherwise) and writes `out/<id>/video/<id>-animations.mp4`, 720 by 720
at 30 a second, H.264. It is one continuous shot, not stills: a title over
the idling figure, then every clip in turn (stand, idle, listen, think,
wave, nod, shake, walk, the figure's own clips, wind-down, asleep), each
eased into the next over about 0.7 s while the previous one keeps moving.
One-frame poses (stand, listen) hold with the idle's breathing and sway on
top, and the figure blinks now and then. Faces are shape-key weights
animated frame by frame: happy with the wave, eyes up with think, a yawn
with wind-down, surprise with the buzz, gill flare or spread wings. Then the
camera pushes in to the head and the expressions run (happy, sad, angry,
surprised, relaxed, blink, winks, the mouth shapes, the four looks). The clip
or expression is named in the lower left of every frame.

Next to the film: `<id>-animations-sheet.png` (24 frames spread over the
film) and `<id>-transitions-sheet.png` (consecutive frames across wave to
nod and happy to sad, to check that in-between frames are in-between).
Rendering uses 4 EEVEE samples a frame (`VIDEO_SAMPLES` in `common/video.py`),
a few seconds a frame on a busy machine, so a film takes under an hour.
`--scale 0.4 --video-step 12` renders a small, sparse test. Frames go to
`video/frames/` and are deleted after encoding. The encoder is `ffmpeg` if it
is on the path, otherwise Blender's own FFMPEG output (which does not move the
index to the front of the file, so the MP4 is not `+faststart`).
