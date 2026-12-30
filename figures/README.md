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
    geom.py          kit units, Part (with corner UVs), surfaces: ellipsoid, lathe, tube, ring, wing sheet, mitten
    face.py          the family face: eyes, lids, mouth, tongue, highlights, blush, as shape keys; FAMILY
    family.py        what the three figures share: face, limb radii, the mitten hand, one roughness
    uv.py            UV unwraps per kind of part (banded body, head, tube, sheet, flat cell) and Atlas
    paint.py         the textures of the three-material scheme: body texture per choice, face atlas, wings
    rig.py           bones, the naming rule, the VRM humanoid map, posing; chain rolls; spring chains
    skin.py          weights from geometry: rigid parts and soft chains; stray weights dropped
    materials.py     plain materials named by role; set_texture for a painted texture (opaque or with alpha)
    texture.py       textures painted with numpy: outline and line distance fields, ramps, discs, noise, PNG
    anim.py          clips baked from pose functions; the shared Walk and Idle; the shared clip faces
    validate.py      skeleton, weights, clipping, combined limits, floor and walk checks
    render.py        review sheets (EEVEE, montage with numpy)
    export.py        VRM 1.0 and VRM Animation export with the VRM Add-on (springs, colliders, faces of clips, thumbnail)
    gltfpost.py      fixes to the exported files, standard library only: part tracks, quaternion signs, exact scales, unused UVs, repacking
    manifest.py      the parts of figure.toml written from build.py: the limits
    pipeline.py      the steps: build, validate, render, export, video
  tools/             review automation: one command per review round, checks, comparison, film (tools/README.md)
  bee/
    build.py         the bee: proportions, parts, kinds, accessories, poses, clips, limits
    figure.toml      the bee's manifest (draft)
  axolotl/
    build.py         the axolotl: proportions, parts, colour presets, face, poses, clips, limits
    figure.toml      the axolotl's manifest (draft)
  butterfly/
    build.py         the butterfly: proportions, wings on hinges, body textures, face with lashes, poses, clips, limits
    wings.py         wing outlines, the UV layout and the ten pattern painters (one texture each)
    figure.toml      the butterfly's manifest (draft)
  out/               generated, not in git (see .gitignore)
    bee/bee.blend    the built model, every part and clip
    bee/bee.vrm      the model, VRM 1.0, with the part tracks of every clip as glTF animations
    bee/clips/*.vrma each clip as VRM Animation: humanoid bones and the clip's face
    bee/textures/    body-<kind>.png, wing-<kind>.png, face.png (painted by bee/build.py)
    bee/limits.toml  the manifest's limits as the export wrote them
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
a step without `build` opens `out/bee/bee.blend` instead. `--leave-out-accessories` deletes every accessory part before export (the packages that ship hold none). Other options:

| Option | Does |
|---|---|
| `--kind`, `--accessory` | The choice shown in the saved `.blend` (the default kind and no accessory). The export always holds every choice |
| `--validate-kinds own,honey` | Check only these kinds (all seven by default) |
| `--only turnaround,kinds` | Render only these sheets: turnaround, kinds, accessories, expressions, face-inbetweens, blink-combos, crossfades, walk-front, small-sizes, stress, clips, wire, and a figure's own (the bee's gestures, walk-side) |
| `--quick` | Fewer stress views |
| `--scale 0.6` | Render tiles smaller, for quick looks while iterating |
| `--debug-glb` | Also write `<id>.glb`, every clip on every bone as plain glTF, for review. Nothing reads it |

Times on the development machine (the bee): build 1 s with its textures
painted, validation of all seven kinds about 150 s (5,425 poses, 2,660 of
them the combined limits, 280 the single limits), all renders about 25 minutes, export with its
thumbnail under a minute.

**Only the textures:** `--steps textures` paints the texture of every colour,
kind or pattern into `<out>/textures/` and builds nothing else. It needs no
VRM Add-on. The butterfly's ten wing patterns take about four minutes; they
are painted again only when `wings.py` is newer.

**The package:** `figure-pack` puts the model, the clips and the texture of
every choice in one zip:

```sh
cargo run --release -p heem-figure --bin figure-pack -- \
    figures/out/bee figures/bee/figure.toml figures/bee/package/bee.zip
```

It also packs the still picture of every choice, from `figures/<id>/previews/`.
After a change to a figure's look, make those again: see "The still pictures"
in [tools/README.md](tools/README.md).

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
forwards (-Y), except where a part sets its own. A chain (feelers, gills,
tails) keeps one roll along all its bones, its local X on the chain's bend
axis (`rig.chain()`, `rig.roll_for_x()`), so no bone of a chain turns its
axes round. All wing bones of a figure share one frame: the bee's point
straight back from their hinges with their z up, so every wing turns about
its own z (+ sweeps back), and the manifest names one axis for all four.
Rolls mirror between `.L` and `.R`.

**Poses.** A pose is `{bone: [(axis, degrees), ...]}` with axes in the
figure's rest space (Blender's): `x` pitches a bone forwards (a nod), `z`
turns the face to the figure's left, `y` tilts the head to the figure's
left; for the left arm `y` lowers it and `-z` swings it forwards. A key
with `.LR` sets both sides, the right one mirrored (`y` and `z` change
sign). Clips are functions of t from 0 to 1 that return a pose, baked to
every frame at 30 a second.

**Parts and meshes.** Each part that moves on its own is its own object
in the `.blend`, with a custom property `part`, the `group` it belongs to
(`always`, or an option group such as `ruff`, `wings-clear`,
`acc-crown`), `bone` if it follows one bone, and `order` for where its
faces go in the joined mesh. For export, the parts of
each group are joined: `bee` (everything always shown, one skinned mesh)
and one mesh per option group, named after it.

**Materials and textures** (R1-16, R1-30). At most three materials, all
plain glTF: `body` (opaque, a base-colour texture), `face` (opaque, a
64 px atlas of flat colours: dark, light, tongue, blush, mouth, rim) and
`wing` (a texture with alpha, for see-through parts). Every part has UVs
(`common/uv.py`): bodies by `banded` (a box of the texture per band
between colour borders; each border is a row of the mesh and a UV seam,
so a stripe's edge is geometry and sharp at 4K from a texture of a few
pixels per band), heads by `spherical` (yaw and pitch, the same angles as
`face.angular_patch`), limbs by `tube`, sheets by `planar`, small flat
parts by `point` (one texel). A colour choice is one small painted body
texture (`paint.Canvas`: 512 px; stripes, belly, limb colour, face patch
with a soft bevelled edge, blush and the accessories' colours), exactly
like the butterfly's wing pattern per choice: the choice's `textures`
names it and the manifest's option carries it. Always-shown parts are one
primitive per material; parts shown per choice (wing sets, accessories)
are their own meshes using the same materials. A small part that only some
choices show can instead live in the body mesh, tucked inside the body by
a body shape (the bee's ruff and stinger, R2-06), so a choice draws one
opaque skinned mesh. The bee: 3 materials, 9 primitives in the file, 3
drawn (4 with an accessory). The face mesh's parts sit on their atlas cells
by `uv.by_material`; its lids (below) take the body texture's head UVs
under them (`uv.OnHead`). Small islands of a colour unlike their
neighbours get a wider gutter (`uv.Atlas(pads=)`) and sit with islands of
their own colour, so the texture's smaller copies do not bleed (R2-07).
Roughness is the family's one value (`materials.ROUGHNESS`, 0.6), no
specular extension.

**Expressions** are shape keys named after the VRM presets: `happy`,
`angry`, `sad`, `relaxed`, `surprised`, `aa`, `ih`, `ou`, `ee`, `oh`,
`blinkLeft`, `blinkRight`, `lookUp`, `lookDown`, `lookLeft`, `lookRight`;
VRM's `blink` binds both blink keys, `neutral` binds none. `smile` is a
custom expression (`face.CUSTOM`): the open-eyed smile, eyes pushed up
from below by the cheeks and mouth corners up; `happy` is the closed-eye
laugh, meant at full weight. Closed eyes are lids (`face.lid_line`): each
column of the eye moves straight down or up, so every in-between of a
blink or a laugh is a narrowing lens of the same eye (R1-01);
`review/face-inbetweens.png` shows them at 0.25, 0.5, 0.75 and 1, front
and at 35 degrees. The closed stroke is 0.44 of the eye's half width thick
in the middle (the laugh's arch 0.50) and stays full along its length
(`lid_line(full=0.6)`), on a grid of 24 columns, and lies
0.6 mm further off the head than the open eye, so it stays one solid arc
at three-quarter view and 2 px dark with the figure 64 px tall (R2-01).
Sad and angry lower a lid of the head's colour over an
open eye (`FaceSpec(lids=True)`, `face.lid_shapes`) instead of cutting the
eye, so a blink still closes the eye under them. The lid is a hairline at
rest, follows the eye in surprised and the looks, and each of its corners
takes the head's own UV under it (`uv.OnHead`), so it is the colour of
the head it covers, gradients included (R2-02). The face part casts no
shadow in the review renders (`visible_shadow` off): its patches float a
few millimetres off the head, and the target renderer draws no cast
shadows. Overrides (R1-17): no
expression mutes the mouth (`overrideMouth` none: the visemes only ever
open the neutral mouth, so they add onto every mood's mouth); only the
closed-eye happy (and the custom yawn) block blinking. The blinks blend
look-at out (`overrideLookAt` "blend", R4-01), and the face's blink lids
close the eye cleanly over every mood (see "Automatic since round 4's
review"). The pointing mittens are custom expressions too:
`handPointLeft` and `handPointRight` (`family.HAND_POINT`). Each `body-*` shape key
becomes a custom VRM expression named in camelCase (`bodySlim`,
`bodyRound`) that binds every mesh the shape moves, so a choice sets it by
name.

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
bumblebees, fatter in front than behind). The skeleton never changes. Two
more show or hide a part of the body mesh: `body-ruff` brings the ruff out
of the body (the bumblebees; at rest it is a thin ring hidden inside), and
`body-no-stinger` tucks the stinger in. A choice holds them at load as the
custom expressions `bodyRuff` and `bodyNoStinger`.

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
  shared clip faces (`anim.SHARED_FACE`, eased in and out over 0.15 s) and
  the figure's `CLIP_FACE`: expressions such as `blink`, `aa` or `smile` as
  expression tracks, and the gaze (`lookUp` and the rest) as the lookAt
  node's rotation, as the specification defines it (+Z ahead, yaw about Y,
  pitch about X). The VRM Add-on 4.10.5 writes a moving target instead,
  which three-vrm rejects; `gltfpost.add_look_at_track` writes the rotation.
- **Springs.** Each chain in `SPRINGS` (default: the feelers) gets an end
  node at its tip, a bone named `<kind>.<side>.end` (`feeler.L.end`,
  `tail.end`) a quarter of the last bone's length beyond it, added at
  export. VRM never turns a chain's last joint, so with the end node the
  last real bone swings too. Every spring's centre is `hips`; every joint
  has a little gravity (`export.SPRING_GRAVITY`, 0.08, straight down), so
  a chain settles when the head tilts (R1-25). The spring owns a chain's
  bones after its root: clips key them at rest and the part tracks leave
  them out (`rig.spring_followers`); a clip moves the root only. Colliders,
  each in its own collider group used by every spring: a sphere in the
  head (the head's smallest radius) on `head`, a capsule on `spine` from
  the hips to the neck (radius `BODY_COLLIDER_RADIUS`, 0.45 kit units), and
  a 4 cm sphere in each hand (`HAND_COLLIDERS`, `HAND_COLLIDER_RADIUS`), so
  a waving hand pushes a feeler or a gill aside; a figure may give its own
  `COLLIDERS` (the hands are added to them). Each is shrunk, if needed, so
  that no spring joint lies inside it at rest (`export.json` reports the
  radii).
- **Clean numbers.** Every rotation track keeps one quaternion sign from
  key to key (`gltfpost.canonical_rotations`, and when the clips are
  baked), so a reader that blends components never spins a bone the long
  way (R1-22). Node scales that are 1 but for rounding are dropped
  (`gltfpost.exact_scales`). The `.vrm` carries a 512 px thumbnail in its
  meta, rendered at export.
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
  `export.json` lists the rest-space and own axes of every extra bone
  (`manifest_axes`: `x`, `y`, `z`, `lx`, `ly`, `lz`, each in node axes).
  Bones whose motion is about one of their own axes (consistent chain
  rolls, one wing frame) need only a letter.
- **Humanoid bones** use VRM's normalised frame: each bone at rest has no
  rotation, x points to the figure's left, y up, z forward. `x` pitches a
  bone forward (a nod), `y` turns the face to the figure's left or swings a
  left arm back, `z` tilts the head to the figure's right or raises a left
  arm. (From the poses' Blender axes: x stays x, z becomes y, y becomes -z.)
- **Degrees from the rest pose; values for the left side.** The `.R` twin
  turns by the same degrees about the axis with its y and z negated (for a
  letter: `x` keeps its sign, `y` and `z` change it).

**Limits: one format for every figure** (R1-34), written by the export
from `LIMITS` and `LIMITS_COMBINED` in build.py (`common/manifest.py`) into
`out/<id>/limits.toml` and, between the lines `# limits: begin` and
`# limits: end`, into figure.toml:

```toml
[limits]                      # joint limits: one axis at a time, every other joint at rest
head = [{ axis = "x", range = [-18, 20] }, { axis = "y", range = [-40, 40] }]
"wing-fore.1" = [{ axis = "z", range = [-30, 22] }]

[limits.combined]             # safe together: any mix of these on all joints at once is clear
head = [{ axis = "x", range = [-18, 20] }, { axis = "y", range = [-40, 40] }]
```

The key is the bone's name without its side (`upperArm`, `wing-fore.1`
for `wing-fore.L.1`), quoted when it holds a dot. Each value is a list of
`{ axis, range }`, applied in list order about the rest frame; axis is a
letter or a vector in the frames above. `[limits]` are joint limits: each
axis on its own is clear. `[limits.combined]` are smaller ranges that stay
clear in any combination, checked by the validator's combined pass; an aim
or look-at layer that mixes axes keeps to them.

## The checks

`common/validate.py` checks these and writes `out/<id>/validation.txt`:

1. **Skeleton:** the required VRM humanoid bones, their humanoid parent
   chain, one root (`hips`), the T-pose within 5 degrees, the naming rule
   and where each kind of extra bone hangs, and mirrored rolls.
2. **Weights:** every vertex weighted, weights summing to 1, at most four
   bones, rigid parts 100 % on their bone; no weight below 0.02
   (`skin.CLEAN`, R1-29).
3. **Clipping:** for every kind, with every accessory shown, the deformed
   meshes are tested triangle against triangle (BVH overlap) in the rest
   pose, in each stress pose (`STRESS` in build.py) and in every second
   frame of every clip. Pairs that are meant to touch are listed in
   `ALLOW`: anywhere (the face on the head), or only near a joint, such as
   an arm where it enters the body (a pair listed more than once may touch
   near any of its joints). Outside its joint, a joined pair may
   still graze (sink less than 0.025 kit units, about 7 mm), such as an
   upper arm lying against a round belly. Hidden contacts, where both
   triangles lie inside a third closed part, do not count.
4. **Single limits**: each end of each axis of `LIMITS` alone, over the
   standing pose (that bone's turns replaced by the one axis), through the
   same clipping test: the poses the review tool's `limits.overlaps-single`
   tests. The two still allow contacts differently: the validator by
   `ALLOW` zones round a joint plus a 7 mm graze, the tool by the contacts
   already present at rest or standing, grown by 4 % of the height, with
   no graze; a limit that passes the tool passes here.
5. **Combined limits** (R1-24): `LIMITS_COMBINED` at the corners of each
   group of joints that move together (`COMBINED_GROUPS`: shoulder, upper
   and lower arm; spine, chest, neck and head; the legs; an arm with the
   head), every axis at one end or the other at once (groups of up to
   seven axes) and every pair of axes at its four corners, through the same
   clipping test.
6. **Floor:** no clip but those in `FLOOR_FREE` (a hover) puts any part
   more than 1 mm below the floor; for the walk, the lowest point of each
   foot, how high a swinging foot clears the floor, and the stride and
   cycle (`walk:` in validation.txt, with `stride_measured`: the planted
   foot's speed on the baked clip times the cycle, which the export writes
   into figure.toml).

The joint limits in `LIMITS` are the ends of the stress poses that pass for
every kind. The renders in `review/stress.png` are for checking by eye; a
passing check is not enough.

## Making another figure

Copy the shape of `bee/build.py`. A figure module gives `ID`, `NAME`,
`bones()`, `build_parts()`, `skin_rules()`, `KINDS` and `ACCESSORIES`
(or other option lists in the same form), `FIXED_COLOURS`, `ALPHA`,
`DOUBLE_SIDED`, `CLIPS` (with a `stand` clip), `STRESS`, `ALLOW`,
`LIMITS`, `apply_option_shapes()`, and `HEAD_C` / `HEAD_R` for the face
and the look-at offset. Then call `common.pipeline.main(module)`.

Useful pieces:

- `geom.tube()` for anything round along a path (limbs, feelers, gills,
  tails), `geom.lathe()` for bodies (`vs=` puts rows where you want them:
  on colour borders), `geom.ellipsoid()`, `geom.torus_ring()`,
  `geom.sheet()` and `geom.filled_sheet()` (an even grid inside an
  outline) for flat parts, `geom.mitten()` / `family.hand()` for the
  family's hand.
- `face.build_face()` for the whole face on an ellipsoid head, with
  `FaceSpec.family()` for the family face.
- `skin.chain()` through `skin_rules()` for limbs and chains, or a `bone`
  in the part's info for rigid parts.
- `rig.mirrored()` to write only the left side; `rig.chain()` for a chain
  with one roll.
- A head that is not an ellipsoid: `geom.superquadric_gauge()` (or any
  gauge function) with `geom.star_surface()` for the mesh and
  `face.GaugeHead` for the face, which then lies on the same surface.
- `geom.sweep()` for a shape swept along a path with its own cross-section
  and an upright frame, such as a flattened tail or a fin along it.
- `face.build_face(eye_fn=, mouth_fn=, highlight_fn=)` for a figure's own
  eye and mouth shapes; `FaceSpec(rim=)` for a pale ring round each eye
  (material `rim`), `blush_at`, `blush_r`, `blush_sy` to place the blush.
- Optional figure attributes read by the pipeline: `paint(texdir)` (paint
  the choices' textures before the build and fill each choice's
  `textures`), `OPAQUE` (materials whose textures carry no alpha; default
  body and face), `VALIDATE_KINDS`, `KINDS_SHEET`, `KINDS_COLUMNS`,
  `KINDS_VIEWS`, `CLIP_FACE` (a clip's face, over the shared ones; `None`
  removes one), `RENDER_FULL`, `RENDER_HEAD`, `RENDER_SHADOW_JITTER`,
  `REVIEW_SHEETS`, `SPRINGS`, `COLLIDERS`, `BODY_COLLIDER_RADIUS`,
  `HAND_COLLIDERS`, `HAND_COLLIDER_RADIUS`, `LIMITS_COMBINED`,
  `COMBINED_GROUPS`, `FLOOR_FREE`, `WALK` (the `anim.Walk`, for the walk
  report), `FACE_CUSTOM` (the face's custom expressions, default `smile`),
  `MATERIAL_INPUTS`.

## Adopting the shared systems (axolotl, butterfly)

Each item is independent; old parameters keep working until a figure
adopts it. Nothing below breaks a figure that has not adopted it, except
where marked "automatic".

**Automatic for every figure on its next build** (nothing to change, but
look at the renders): lid-style blink and laugh and the new `smile`
custom expression in `face.eye_shapes` / `mouth_shapes` (a figure with its
own `eye_fn` gets a `smile` key equal to neutral until it adds one, and no
expression is then exported for it); the overrides (no mouth muting,
blinking under sad, angry and surprised); spring gravity 0.08 and hand
colliders; clips keying only each spring chain's root (move a chain's
motion from its `.2`/`.3` bones onto `.1`, or it is lost); quaternion
signs, exact scales, the thumbnail; stray weights below 0.02 dropped;
roughness 0.6 for every material that does not set its own (the axolotl:
delete `MATERIAL_INPUTS` roughness 0.78 and "Specular IOR Level", R1-32);
the shared clip faces (`anim.SHARED_FACE`: wave smiles, nod smiles a
little, think looks up and aside, listen, asleep, wind-down yawns; drop
your own `CLIP_FACE` entries for these unless you mean to differ); the
standard sheets `face-inbetweens.png` and `small-sizes.png`.

**Automatic since round 2's review** (nothing to change; look at the
renders): the closed eye (R2-01: stroke 0.44 w, laugh 0.50 w, full along its length, 24 columns,
the closed keys 0.6 mm off the head; a figure with its own `eye_fn` should
match the thicknesses); sad and angry keep the highlights' size (a blink
under them used to leave an inside-out highlight below the closed eye); the mood lid flush (`face.LID_LIFT`), a hairline at
rest that follows the eye in surprised and the looks; no cast shadow from
the face in renders; the mitten 10 % over the wrist (`family.HAND` width
0.13, thick 0.105); the walk's `stride` and `cycle` in figure.toml written
by the export from the baked clip (`validate.walk_stride`,
`manifest.write_walk`: do not type them; the `walk = { ... }` line must
exist); the head's step nod lags the step a little; validate.py tests each
`LIMITS` end alone over the standing pose, as the tool does (expect new
clipping lines where a limit collides over `stand`).

**Automatic since round 3's review** (nothing to change; look at the
renders):

- **Crossfades** (R3-01). Every mix of two moods is a drawn in-between:
  the highlights of a closing eye keep their size and slide onto the
  closed stroke's middle line (`face.HIDE_K`, `size["lines"]` from
  `eye_shapes`), passing under the dark only at about 80 % closed; a
  mouth that shows no tongue (sad, angry, relaxed) hides a small tongue
  just under itself (`face.TONGUE_OFF_LIFT`), so a blend towards it keeps
  a shrinking tongue until about 80 %, never a plain dark bar. The
  open-eyed `smile` lifts its top with its lower lid (`face.SMILE_EYE`),
  so a blink added onto it closes into a stroke, not a dash, and its mood
  lid follows it. Crossfades are direct: the runtime needs no sequencing
  rule. Sheets: `review/crossfades.png`, `review/face-inbetweens.png`
  (now with the yawn and surprised rows). A figure with its own `eye_fn`
  without `lines` keeps the old shrinking highlights.
- **Yawn** (R3-02). A custom expression `yawn` (`face.CUSTOM`): the eyes
  squeezed shut in a bold flat arch and a tall round mouth (0.7 times as
  wide as `aa`, 1.4 times as tall); it blocks blinking
  (`face.CUSTOM_OVERRIDES`). The shared wind-down face
  (`anim.SHARED_FACE`) opens the mouth a little, brings the yawn in over 6
  frames, holds it, takes it out over 6, then a slow blink, then
  `relaxed`. A figure's mouth_fn that wraps `face.mouth_shapes` gets the
  yawn mouth (widened as its other shapes); tip the head back in the
  figure's wind-down pose between about 0.15 and 0.55 of the clip.
- **Surprised and relaxed** (R3-15): surprised's eyes 25 % wider, 30 %
  taller and raised a fifth of their half height (`face.SURPRISED`; the
  lid goes up with them), bigger highlights, a tall O; relaxed a
  curved lowered lid and a soft closed smile.
- **Walk weight** (R3-10). `anim.Walk` shifts the hips over the planted
  foot (`hip_shift`, kit), rolls the pelvis (`hip_roll`), tilts the chest
  over the planted foot (`chest_counter`) and the head back against it
  (`head_tilt`), and sets the feet nearer the midline (`narrow`); the legs
  reach for the feet in 3D, so the feet stay planted and the stride is
  unchanged. Defaults (0.03, 3, 1.5, 1.5, 0.15) are the bee's and the
  butterfly's half strength; a waddle wants about twice that. If the hips
  bone's head is not at the hip joints' height, pass `hip_pivot`.
  Sheet: `review/walk-front.png`.
- **Review light** (R3-11). `render.setup()`: the world lights at
  `WORLD_LIGHT` 0.3 and shows the backdrop at full strength, the lights
  are 110, 35, 80 W, Standard view, every shadow jittered, 24 samples. A
  painted colour renders close to itself where it faces the camera
  (#EFA6BD as #ECA8BF; round 3: #FFFBFF). The review tools' renderer
  (`tools/blendkit.py`) has the same set-up.

**Automatic since round 4's review** (nothing to change; look at the
renders):

- **A blink always closes** (R4-01, `face.blink_layers`). VRM adds
  expressions vertex by vertex, so a mood that moved the open eye
  (surprised, smile, a look) also moved a blink's closed stroke and left a
  slit. Each eye now has three more patches: a blink stroke (dark, a
  hairline under the open eye at rest, widened by the blink into the closed
  stroke) and two blink lids in the head's colour (material `lid.L` /
  `lid.R`, so only with `lids=True`), which wait sunk 9 mm in the head
  exactly where they close (`BLINK_LID_SINK`) and are lifted out by the
  blink over everything a mood left of the open eye. They follow only the
  eye's translation, so a look added onto a blink moves the closed eye
  whole. Under the blink alone they stay under the eye until about 85 %.
  The blink's highlights shrink to nothing at 1.0 (`HIDE_K`); smile and
  relaxed keep their highlights' size. The lids take the head's UV where
  they lie closed (`uv.OnHead` reads `part.uv_keys`). The eye grid has 3
  rows (`EYE_NV`), paying for the new triangles. The export: the blinks
  blend look-at out, relaxed no longer blocks the blink; the tool's
  `face.override-look-at` does not count a blink that blends it. A
  figure's lashes on the closed eye must lie above `face.BLINK_LID_LIFT`.
  Sheet: `review/blink-combos.png` (blink 0.5 and 1.0 over every mood and
  look, front and 35 degrees, looks scaled by 1 - blink as played).
- **Relaxed** (R3-15): with `lids=True` the mood lid comes down in a soft
  arch (`face.RELAXED_LID`), the cheek lifts the lower lid a little
  (`RELAXED_EYE`), the highlights sit under the arch.
- **The pointing mitten** (R3-05, R4-04): `family.hand()` returns its
  vertices with a shape key `handPointLeft` or `handPointRight` (by the
  wrist's side), which `geom.Part.add` picks up: the mitten closes into a
  soft fist with one blunt finger on the thumb's side, a straight shaft
  about a third of the palm's width with a round cap (R5-02;
  `geom.mitten_point`, `geom.POINT`). The paddle's poles lie on the arm's
  line, so the finger is made of rings: two for the cap, one for the
  shaft, the rest the fist; 16 by 10 is rounder than 14 by 8. The export writes each as a custom expression binding
  every mesh it moves. Pass `family.hand()`'s vertices to `Part.add`
  unchanged, or the key is lost.

**Gestures** (R3-05, R4-04), by hand: `common/gesture.py`. Every pointing
helper puts the pointing mitten in the gesture's `"face"` (`hand=False`
leaves it off; `gesture.face_of(p)` returns the face): a sheet sets it
with `render.set_face()` after posing (the bee's `GESTURE_FACE`), a clip
returns it in `CLIP_FACE`. `point_across(..., hips=)` also turns the
whole figure from the hips, the thighs turning back so the feet stay put:
short arms clear the far side of the body only when the body turns well
round. `point_forward(arm_l)` turns the pointing shoulder forward with a
lean into it and a nod, and by default (`face_viewer`) turns the head back
so the face stays square to the viewer; give it an arm straight out at
shoulder height towards the camera, a little outward so the fist sits at
the body's edge from the front, and `tilt=0` for a level head. An arm
raised beside the head reads as the wave (R4-04). An arm
pose that lifts a forward arm lists `y` before `z` (`z` first and then
`y` only rolls it). Merge a gesture over a pose that turns the thighs by
joining the turns (the bee's `layered()`). `point_across(arm_l)`
turns the spine and chest towards the target, leans the chest that way
and turns the head further, so a short arm's line runs past the far side
of the body; `point_high(arm_l)` leans away from the raised arm and looks
up. Each takes the figure's own arm pose (left-side terms, within its
limits) and returns a pose layer for the right side (`side="L"` for the
left) with a suggested gaze under `"face"` (`gesture.pose_only()` drops
it). The chest and spine then need a turn (`z`) in `LIMITS` (the bee:
spine 8, chest 12). **Chains** (R1-23), by hand: `rig.flat_chain(points)`
lays a chain's points into one plane and returns its normal; pass that as
`chain()`'s bend axis and every bone has exactly the same local X.

**Lid colour** (R2-02). Give the lids the head's own UVs:
`on_head = uv.OnHead(ATLAS.box("head"), HEAD_C)` and
`"lid.L": on_head, "lid.R": on_head` in `uv.by_material`. Each corner
takes the head's UV where the lid lies when lowered (the mean of its sad
and angry positions). Remove a painted lid spot (the axolotl's
`LID_SHADE`): it would now show through.

**Arms** (R2-09). `family.arm_taper(q, upper=, wrist=, swell=)` is the
family's arm: full over the upper arm, easing to a wrist a little thinner
than the mitten, a slight forearm swell; q = 0 at the shoulder joint.
`family.plush_arm_radius(q, shoulder=, **taper)` adds the round shoulder
inside the body, `shoulder` being where the joint lies along the tube (the
bee: `lambda q: family.plush_arm_radius(q, ARM_Q)`). `family.arm_radius`
is `arm_taper`. A figure's own `arm_radius` is untouched. A limb that
darkens part-way down: `paint.Canvas.ramp(box, colour, a, b)` (a soft edge
between v = a and b of `uv.tube`'s v, root to end), or
`paint.Canvas.cuff(box, colour, v, curve=)` for a clean cuff line at v,
bent slightly round the limb (R5-05).

**Walk personality** (R2-08). `anim.Walk(..., lean=, bounce=, head_bob=,
arm_style="swing" | "pump" | "flap", pump=, arm_out=)`, all off by
default; `WALK.push_off(t)` is a 0..1 pulse at each push-off for timing a
wing flick or tail accent in `extra`. **Idle accent** (R2-14):
`anim.Idle(..., accents=[(start, length, fn)])`, fn(u) a pose layer over
that part of the loop; helpers `anim.shiver`, `anim.pulse`,
`anim.window`. **Texture gutters** (R2-07): `uv.Atlas(..., pads={box:
pixels})`. **A hidden part weighted where it shows**: `key=` in a
`skin_rules` entry weights by that shape key's positions.

**Family face** (R1-15, R1-14). In build.py:
`FACE = F.FaceSpec.family(mouth_y=..., ...)` (only what differs; keep
`gaze` scaled to your eye spacing), and pass a lid material to
`build_face`: `mats = dict(dark=, light=, tongue=, mouth=, lid="lid")`.
The lids come out as materials `lid.L` / `lid.R`; point them at the body
texture's head colour round each eye (see three materials, below). Before
three materials, give `lid.L` and `lid.R` the body colour in
`FIXED_COLOURS` (or `FaceSpec(lids=False)` to keep cut eyes). The axolotl
drops its own eye construction and rim for the family's eyes and
highlights; a species cue goes in the mouth's width (`mouth_fn`), not
the eyes. To paint the blush instead of a see-through blush patch:
`FACE.blush_mesh = False` and `cv.tint()` in the painter (see the bee's
`paint()`).

**Hands and limbs** (R1-15). `family.hand(wrist, along, front)` for each
hand (a rigid part on `hand.<side>`); arm tubes with
`radius=family.plush_arm_radius` (a soft round shoulder, then the
family's taper to 0.098 at the wrist; see "Arms" above), the tube's path starting well inside the body (the bee's at
0.20 kit from the middle, a little below the arm's line) through the
shoulder joint, elbow and wrist, weighted with a soft `blend` (0.13); at
rest lower the shoulder bone by `family.SHOULDER_DROP` as well as the
upper arm, so no horizontal stretch of arm shows; allow the arm inside the
body round the shoulder bone (`("arm.?", "body", ("shoulder.?", 0.56))`;
a pair may now have several zones). Legs 0.11 to 0.12.

**Three materials and textures** (R1-16, R1-30). In build.py:
1. An atlas for the body texture: `ATLAS = uv.Atlas((512, 512), {"head": (0, 256, 512, 256), "body": ..., "arm": ..., ...}, pad=2)`.
2. In `build_parts()`, every chunk added with `face_uvs=`:
   `uv.spherical(v, f, ATLAS.box("head"), HEAD_C)` for the head (it uses
   the direction from the centre, so it also fits a `GaugeHead`),
   `uv.cylindrical(...)` or `uv.banded(...)` for the body (banded when a
   choice paints bands, with `geom.lathe(vs=...)` rows on every border),
   `uv.tube(v, f, box, path)` for limbs, gills and tails,
   `uv.planar(verts2d, faces, box, xy_box)` for fins and wings (the
   butterfly already has its wing UVs), `uv.point(f, ATLAS.cell(name))` for
   small flat parts. Every material name becomes `body` (or `wing` for
   see-through parts).
3. The face: `uv.by_material(face, {"face-dark": at.cell("dark"), "face-light": at.cell("light"), "tongue": at.cell("tongue"), "lid.L": (uv.head_uv(FACE.eye_x, FACE.eye_y, ATLAS.box("head")), "body"), "lid.R": (...)}, "face")`
   with `at = paint.face_atlas_layout()`.
4. A `paint(texdir)` function: for each choice, `cv = paint.Canvas(ATLAS)`,
   `cv.fill(box, colour)` per region, `cv.patch()` for a patch on the head
   (a belly, a face patch: soft edge and an optional rim), `cv.tint()` for
   the blush, then `k["textures"] = {"body": cv.finish(path), "face": face_png}`;
   `paint.face_atlas(colours, path)` once (or per choice if a face colour
   changes per choice, as the axolotl's rim did).
5. `FIXED_COLOURS = {"body": "#FFFFFF", "face": "#FFFFFF"}` (and `wing`),
   `OPAQUE = {"body", "face"}`, `DOUBLE_SIDED = {"wing"}`.
6. figure.toml: each choice gets `textures = { body = "textures/body-<id>.png" }`
   and loses `colours`; `optional` lists only the meshes left.
The axolotl's belly becomes a `cv.patch()` (R1-09: a soft painted edge,
not a staircase of quads); its colour presets become one body texture
each. The butterfly keeps its `wing` texture per pattern and adds the
body texture for the body, head, arms, legs and feelers.

**Walk and idle** (R1-18, R1-19). In build.py:
```python
SOLE = [(forward, up), ...]          # the foot's underside from the ankle at rest
WALK = anim.Walk(HIP, KNEE, ANKLE, SOLE, stride=0.5, cycle=18, lift=0.06, bob=0.05,
                 sway=6, twist=4, arm=20, arms={"upperArm.L": [...], "lowerArm.L": [...]},
                 extra=lambda t, state: {...})   # a tail's S-swish, a wing flutter
idle = anim.Idle(STAND, HIP, ANKLE, cycle=120, extra=lambda t: {...})
CLIPS["walk"] = (WALK, WALK.cycle, True); CLIPS["idle"] = (idle, idle.cycle, True)
```
`HIP`, `KNEE`, `ANKLE` are the left leg's joints with the leg straight
down. Personality is in the numbers: the axolotl a waddle (bigger `sway`,
a slower `cycle`, small `lift`, a tail swish in `extra`), the butterfly
light steps (higher `lift`, more `bob`, a wing flutter in `extra`), and
the options above. In figure.toml: a line `walk = { loops = true }` in
`[clips]`; the export fills in `stride` and `cycle`. Add
`FLOOR_FREE = ["hover"]` for clips that leave the floor on purpose.

**Rolls and wings** (R1-23). Chains with `rig.chain(name, points, parent,
bend_axis, side="L")`; drivers and limits then name a letter. One frame
for all wing bones (the bee's: pointing straight back, `roll=(0, 0, 1)`).

**Limits** (R1-24, R1-34). In build.py keep `LIMITS` (rest-space letters,
as now) and add `LIMITS_COMBINED` (start from LIMITS; the validator's
combined pass shows what to shrink). In figure.toml replace the
`[limits]` section with the two lines `# limits: begin` and
`# limits: end`; the export writes the section between them in the one
format above (it maps rest-space letters to node axes with
`manifest_axes`, so the butterfly's `lz`/`lx` limits come out as letters
or vectors).

## The bee: proportions and the arm range

A proportion change (R1-04, R1-05), not a rig tweak: the head is round
and 53 % of the standing height (radii 0.76, 0.74, 0.77 kit; 0.84 m
standing without the feelers); the belly 10 % wider; plush arms
(`family.plush_arm_radius`: a soft round shoulder, then the family's
taper from 0.135 round the upper arm to 0.098 at the wrist, R2-09) that
come out of the upper body's side just under the head, 0.28 + 0.25 kit
long (6 % shorter than round 2's, so the hands hang by the hip line).
The arm darkens into the dark mitten part-way down the forearm at a clean,
slightly curved cuff line (`Canvas.cuff`, R5-05), so the hand reads as the
arm's end, not a glove or a smudge. The mitten is 16 by 10. The shoulder
bone reaches out to the joint (0.64 kit from the middle), so a raised arm
passes beside the head, and at rest it hangs down too
(`family.SHOULDER_DROP`, 18 degrees), so there is no shoulder shelf and
the hands rest by the belly's sides; legs of 0.46 kit, tapering about a quarter from the thigh to just above the ankle and flaring a little into a boot's cuff, over a rounded boot of a foot 1.4 times as long as it is wide, toe forward, with a flatter sole, a rounder toe and a narrower heel (R4-06), the knees softly bent a few degrees when standing (`STAND`, `LEGS_SOFT`), the foot shorter than the shin, so a walk
reads; the head pivots under the back of the head, and the neck and chest
share looking up. The wing hinge sits high on the back under the neck,
the fore wings raised 10 degrees, so the wings frame the head; the hind
wings sit 4 mm behind the fore wings and never cross them. Measured on the
built model (BVH overlap with the head and the face):

| | |
|---|---|
| Head share of the standing height | 0.53 |
| A straight arm raised beside the head | upper arm 72 up with the shoulder shrugging 20 (R2-13), clear |
| Highest hand top within the limits (the tool's `reach` check) | 26 mm (0.058 head heights) above the head's middle; pointing high adds the lean |
| Looking up (head 18, neck 8, chest 8) | 34 degrees, clear |

Gestures (left side terms; `review/gestures.png`):

| Gesture | Pose |
|---|---|
| Arms resting at the sides | shoulder down 18, upper arm 46 further down and 14 forward, elbow 42 forward: hands by the belly |
| A raised hand waving | shoulder up 10, upper arm 46 up, forearm 32 further up: the hand beside the head, above its middle |
| Pointing high (R1-04) | shoulder up 20, upper arm 50 up and 12 forward, forearm 8 and hand 15 further up; spine 6 and chest 8 leaning away from the arm; chest 6, neck 8 and head 16 looking up, the head turned 16 towards the hand: the arm points up beside the head, the hand at eye height and clear of the face, not at the cheek. A hand above the head's top is out of reach of arms this short (shoulder 1.15 kit up, arm and hand 0.8 kit, head top 2.8); appeal comes first |
| Hand at the jaw (`think`, R4-07) | shoulder up 14 and forward 10, upper arm 22 up and 48 forward, elbow 75 and turned 30 in, hand 20: the mitten against the lower jaw on its own side (found by a search that keeps it touching the jaw and the forearm clear of the head); the head tilted 8 into the hand, turned a little away and up, the chest leaning 3 towards it; the head rocks 1.5 against the hand and the hand pats 3 degrees |
| Pointing across (R3-05) | `gesture.point_across`: shoulder 25 forward, upper arm 8 up and 82 forward (its limit), nearly straight, the pointing mitten; the whole bee turning 26 from the hips (a step; the feet stay put), the spine and chest 20 more, the chest leaning 6 towards the target, the head 2 more and looking along the arm: the arm runs along the bee's own front and the mitten leaves the far side of the body |
| Pointing forward (R4-04) | `gesture.point_forward` with `face_viewer`: shoulder 12 forward, upper arm 8 up and 58 forward (32 out from straight ahead), elbow 4, the pointing mitten; the chest turning the shoulder forward 8 and leaning in 6, the head turned back by the same 8 so the face stays square to the viewer, level with a nod of 3: the arm straight out at shoulder height towards the camera, the fist at the body's edge from the front, unlike the wave's hand up beside the head |
| Pointing to the side / behind | upper arm level / 35 back, the pointing mitten |
| Both hands held together in front | shoulders forward 22, upper arms forward 62 and down 44, elbows 62 |
| Head | turn 40 (plus neck 15), tilt 15 (plus neck 5), down 20 (neck 10, chest 10), up 18 (neck 8, chest 8) |

**Limits** (R2-13, R1-24). Each end of each joint limit is clear alone over
the standing pose (the tool's `limits.overlaps-single` and the
validator's single-limit pass), and `[limits.combined]` in every mix. Wider
than round 2: the shoulder shrugs 20 (15 in combination), the chest
bends 8 to each side. Narrower where a limit collided over the standing
pose: the head nods 14 alone (8 in combination; looking down shares it
with the neck and chest), the upper arm lowers 52 and swings 82 forward,
the elbow bends 95 (68 in combination; the hand meets the round
bumblebee's belly beyond), the thigh lifts 42 (40 in combination, the knee
70 with it), the hind wings sweep forward 25.

**Clips.** The walk is `anim.Walk`, a busy little walk (R2-08): two steps
in 0.6 s, the figure moving 0.186 m a cycle (`stride`, measured on the
clip), each swinging foot about 21 mm clear of the floor, no foot ever
below it, a dip just after each contact and a spring up from it
(`bounce` 0.035 kit), the body leaning 4 degrees into the walk, the chest
swaying 4 degrees towards the planted foot, the elbows pumping as each arm
comes forward, the head nodding 3 degrees after each step, and the wings
flicking forward on each push-off; from the front the hips shift 1.2 cm over the planted foot with a 5 degree pelvis roll, the chest tilting over that foot and the head against it, the feet a little nearer the midline (R3-10, `review/walk-front.png`) (`review/walk-side.png`, over a floor
line). The idle is `anim.Idle`: two
breaths of the chest (4 degrees) and spine (2.5) and one shift of weight
from foot to foot (1 cm of the hips, both feet planted) in 4 s, the head
lagging the chest by a quarter cycle and tilting 5 degrees; the bee's
accents (R2-14) are a two-beat wing shiver a third of the way in and a
feeler twitch, the left one first, near the end. Wing beats run
at 5 a second with a 30 degree swing (R1-20): 6 frames a beat at 30 fps
and a third of 15 fps, so it never strobes or runs backwards; a blur card
would need a fourth primitive and a way to show and hide it by beat rate
that glTF does not have, and the renderer can add a blur as a style pass
later.

**Kinds** keep one head and one set of limbs; the body shapes and the
textures change. The ruff and the stinger are part of the body mesh
(`body-ruff`, `body-no-stinger`), so every kind draws the bee and one wing
set. The wing texture is 256 by 128, one layout per wing set, each island
turned along the texture and stretched to fill its box (about 70 % used,
R2-16). The honey bee is amber with brown stripes and dark legs,
apart from the own colours (yellow and slate). The dark kinds' face patch
has a soft edge with a slightly darker bevel, painted. The crown is about
330 triangles, the pollen baskets 60 % larger. Triangles (R3-12, R4-01):
8,680 drawn by default, 9,112 in the heaviest choice (with the flower; the
blink lids and stroke cost 188 after the eye's rows were halved, the 16 by
10 mittens of R5-02 184), from
9,256 and 9,908: the head 32 by 20, the ruff 40 by 6, the scarf, flower,
feet and feelers lighter; the body kept at 32 sides (fewer made the
shoulders and hind wings touch it at their limits).

**Notes.**

- **Body shapes are an addition.** character-control.md lets an option
  change colours, textures and shown parts only. The bee's kinds also set
  the custom expressions `bodySlim` / `bodyRound`; figure.toml marks this.
- **VRM Animation carries humanoid bones and the face only.** Wing, feeler
  and stinger motion of each clip is the clip's glTF animation in
  `bee.vrm` (part tracks), and described as drivers in figure.toml;
  `buzz.vrma` holds only the standing pose.
- **The wings are see-through** (glTF `BLEND`, the pane at the kind's
  alpha, rim and veins opaque in the texture): a clear bee wing cannot be
  a cut-out. All four wings are one primitive, the hind wings' faces
  first, so they draw in a fixed order and never flicker by sorting
  (R1-27); the outline is the mesh's edge, so it stays sharp.

## The axolotl

```sh
blender --background --factory-startup --python figures/axolotl/build.py -- \
    --kind pink --out figures/out/axolotl
```

`--kind` picks one of the nine colour presets (pink, wild, gold, cyan, blue,
lavender, mint, albino, melanoid). A preset is one painted body texture and
one face atlas; the geometry is the same for all, so the validator checks
one of them (`VALIDATE_KINDS`). The kinds sheet is `review/colours.png`.

**Shape** (R1-03, R1-04, R2-03). A squat plush. The head is a superquadric
(`superquadric_gauge`, radii 0.98, 0.68, 0.80 kit, squarer seen from
above, an oval from the front; the face on a `GaugeHead`): broad and flat,
53 % of the standing height (1.36 of 2.57 kit, to the top of the head;
the tool's `head-share` reads 0.54, as it counts the body's top that
follows the head).
It sits low on a short, wide pear of a body (`BODY_PROFILE`, widest 0.70
kit at the belly, 0.86 as deep, its bottom 0.25 kit off the floor so a
swinging foot clears it) whose top is hidden in the head. The
body's top follows the head (its skin is on `head` above a soft blend just
under the head's lowest point), so the head turns and nods on a soft neck
instead of cutting through the body. Short thick arms come out of the
body's side just under the head (the joint 0.52 kit out; 0.245 + 0.19
kit, `family.arm_taper` at 0.165 easing to 0.125 with a slight forearm
swell, slimmer only at the root inside the body) and end in mittens 1.2
times the family's; hanging, the mittens end about the hip line. The legs
are stubs (0.15 + 0.16 kit, radius 0.125) set into the belly, so only the
feet and a little of the shins show. Three gill stalks a side, fanned 34
degrees apart, each a tube with five filaments above and below (four-sided
leaves, R5-03) and a soft tip, two bones each. The tail (R3-08) is one form: a single `geom.sweep`
whose cross-section (`tail_profile`, `_tail_contour`) is a thick core,
flattened side to side, with both fin crests fused to it by a soft fillet.
It grows out of the rump (the core 0.48 kit tall where it leaves the body,
tapering to 0.14), runs straight back and gently up, centred, and its end
curves down into a rounded tip. The upper crest starts as a low ridge
where the tail's top meets the rump, keeps the top line level while the
core tapers, and is tallest at 70 % of the tail; a smaller crest below
rises from 25 %, and the upper crest lowers by a third into the tip. The
crests are a plush membrane, 3 to 4 cm thick where they meet the core,
thinning gradually as a wedge to a rounded edge, fuller out along the tail
(so from behind the fin is a soft wedge with a rounded bead at its
edge; R3-08: no plate of even thickness, which read as a
hard-edged shell from behind), with 30 vertices round each section; the paint pales
the membrane towards its edge instead of darkening it. Each section has a fixed number of vertices on the core, on each
crest and at the crest's edge, so no face runs diagonally from core to
crest; the sweep is wound outwards, so the mesh is not flipped when it is
made (a flipped face keeps its UVs on the wrong corners, which drew the
round 3 fin's "rib lines"). Its UVs are the tail straightened (u along
it, v the height off the centre line), so the painter colours the core
like the body and the crests in the fin's colour, paling towards their
edges. The fin shows behind the body in the front three-quarter view.
9,588 triangles (R5-03 won back 864 where nothing shows: the body's top
hidden in the head, the legs set into the belly, the feet, the arms'
length and the gill leaves; the fuller tail spent 400 of them and the
rounder pointing mitten, 14 by 10, 112), 35 bones (19 humanoid, 12 gill, 4 tail; and 7 end nodes
in the `.vrm`). The tail's first joint sits at the rump's surface, so a
swish turns the tail about its root instead of sweeping its thick base
through the body.

**Face** (R2-03, R1-14). The family eyes (`FaceSpec.family`), set wide and
low on the broad face: 28 degrees out on the wider head, so they are
further apart than the family's yet the far eye stays off the silhouette
at three-quarter; the gaze scaled to that spacing; the lids for sad and
angry. The mouth is the axolotl's own (`mouth_shapes`): at rest a wide,
gentle closed grin (`grin`, an arc 0.46 kit wide with its corners 0.07
up, a stroke 0.029 kit (`GRIN_THICK`) in the family's colour, 50 % thicker
at its middle and easing to the corners, so it is a solid dark line 2 px
thick at 64 px on the palest and the darkest presets
(`GRIN_BOOST`, R4-12), 20 degrees under the head's middle:
R3-14 lowered it and narrowed it a little, so at three-quarter it stays a
stroke's width clear of the far eye); the family's open
mouth shapes (speech and moods) are drawn 1.9 times wider (`MOUTH_WIDE`),
so they open out of the grin; `relaxed` is a softer grin under the
family's softly arched relaxed lid (R3-15). The blink is the family's
(R4-01): it closes over every mood and look, the family's larger
surprised eyes included (R3-15). The pointing mitten is the family's soft
fist with one round-capped finger (`handPointLeft`, `handPointRight`,
R5-02), at 14 by 10 so the finger is round. The blush is painted.

**Materials and textures** (R1-16, R1-30, R2-10, R2-15). Two materials,
`body` and `face`, one primitive each, both at the family's roughness
(0.6). Each preset's body texture (512 px) holds the head with a gentle
darker underside that starts well below the face (no band at the head's
base) and, on the pale presets and the pink, a slightly deeper top, the
blush, the body with its belly (the body 40 % towards white,
`BELLY_TINT`: clearly lighter, never white, with a wide feathered edge)
and a gently darker bottom, the arms, legs, hands and feet, the gills and
the fringe, and the tail (its core the body's colour, its crests the
fin's, paling towards their edges). Judged under round 4's corrected
review light (R3-11): the pink is a soft pastel pink (`#F4AEC4`), the
albino a warm near-white (`#F4E2DA`) with a rosy shadow. R4-05 retinted
three: the cyan is very pale, nearly white (`#E9F6FA`, belly `#F7FCFD`)
with a cool blue shadow (`#A9D2E0`) and a paler blue top so its form
shows, cyan gills (`#45C6E0`) fringed in pink (`#F08AAE`); the gold a
light butter gold (`#FFD877`) with a cream belly (`#FFEFC2`) and orange
gills (`#FF9A3C`); the melanoid is a mid slate (`#7A748C`, gills
`#9C90B8`) with a clearly paler muzzle (`#B2ACC0`, the preset's `muzzle`,
a patch round both eyes and the mouth with a firm soft edge, `MUZZLE`) so
its face reads at 64 px. The mood lids take the
head's own colour under them (`uv.OnHead`), the muzzle included. The albino's shading is a warm
rosy shadow, the melanoid has a lighter top and a deeper underside so its
form shows. The face atlas is per preset (the albino's eyes are deep red).

**Clips** (R2-08, R2-14, R3-10). The walk is `anim.Walk` with the
axolotl's own layer (`_walk_parts`), a penguin's waddle rather than a
person's walk: two short quick steps in 0.8 s, the figure moving 0.108 m a
cycle (measured on the clip at export), each swinging foot 13.5 mm clear
of the floor and never below it, the feet set 15 % wider than the hips
(`narrow` -0.15). From the front the whole figure tips over the planted
foot as one soft mass: the hips move 1.5 cm over it (`hip_shift` 0.05
kit) and the pelvis tips 5 degrees the same way (a negative `hip_roll`:
the planted hip lowers and the swinging one lifts, which carries the
swinging foot clear of the belly), and the chest rocks 12 degrees over
the foot in all (`sway` 9 plus `chest_counter` 3). The big head rides
the rock a beat late (0.55 rad) at 55 % of it, so it counter-tilts the
rest (`WADDLE_HEAD`; the shared walk's own head counter-tilt is off). The
arms are held 5 degrees out; the one on the swinging side lifts out 9
more for balance, and both dip 3.5 degrees just after each landing and
spring back (`WADDLE_ARMS`). From the side: a bob of about 1.8 cm with a
dip just after each contact (`bob` 0.035, `bounce` 0.024 kit), the chest
dipping 2.5 degrees forward on each landing (`WADDLE_SQUASH`) and the
head nodding 5 after it, a 2 degree lean into the walk, the arms
swinging 9. The tail swings 15 and 21 degrees (its two keyed bones)
against the rock as a counterweight, the second bone 1.2 rad behind the
first so an S travels down it, and droops 6 and 9 degrees a beat after
each landing; the gills droop 8 degrees a beat after each landing, low
first and top last, and flick back at each push-off (`WADDLE_TAIL`,
`WADDLE_GILLS`; `review/walk-front.png`, `review/walk-side.png`). The idle is
`anim.Idle` with the gills swaying and the tail swishing slowly, and two
accents a loop: a slow ripple up the gills, low to top, and later a flick
of the tail. The gill flare (R3-09, `flare_curve`) squashes the gills
back a little, pops them out past full spread (1.12 times: 40 degrees
forward, the top gill 26 up, the low one 29 down, the middle one 9 up),
settles in two small swings, holds and folds back; the head lifts 3
degrees with the pop, and the face is surprised at the pop and smiles as
they settle. Wind-down tips the head back 12 degrees through the shared
yawn's hold. Clips key the gills' first bones and `tail.1` and `tail.2`;
the springs (gills stiffness 0.9, gravity 0.1, so they follow a nod or a
shake) carry the gills' second bones and `tail.3`, `tail.4`. The gills
and the tail turn about their own axes (`lx` swing or turn, `lz` spread
or lift), so the manifest's drivers and limits name letters.

**Arm range** (left side terms; `review/gestures.png`). The gestures were
found by a search over the arm's turns, with the body's lean, that keeps
the arm and the hand clear of the head, the gills and the body (a hand may
graze the head):

| | |
|---|---|
| Head share of the standing height | 0.53 |
| Highest hand within the limits (shoulder up 30, upper arm 46 up) | level with the head's middle |
| Pointing high, leaning away (spine 6, neck 6, head 10, head up 12) | the hand's top 1.2 cm under the head's middle |
| Looking up (head 20, neck 6, chest 6) | 32 degrees, clear |

| Gesture | Pose |
|---|---|
| Arms resting at the sides | shoulder forward 10, upper arm 44 below level, elbow 12: the mittens by the belly's sides, about the hip line |
| A raised hand waving (R3-04) | the spine 6 and the chest 5 leaning away from the arm, the head tilted 4 with them; shoulder up 20, upper arm 20 up and 8 back, straight; the forearm bends 0 to 8 up and sways 6, the hand wags 20 each way; the free arm swings 12 out: the mitten beside the head at eye height (its middle 1.62 kit up, the head's middle 1.89), clear of the head's outline from the front |
| Hand on the cheek (`think`, R3-04) | shoulder forward 8, upper arm 36 up and 15 forward, elbow 50, hand 10 up; the spine 3, the neck 2 and the head 4 tilting into it (9 in all), the chest 5 and the spine 3 forward: the mitten on the lower cheek below the grin's corner; it pats 3 degrees. The grin's corner itself is out of reach (0.9 kit from the shoulder; arm and hand 0.63) |
| Pointing high | shoulder forward 8 and up 30, upper arm 30 up, the spine, neck and head leaning away |
| Pointing forward (R4-04) | `gesture.point_forward` with `face_viewer`: shoulder 12 forward, upper arm 6 up and 56 forward (34 out from straight ahead), elbow 4, the pointing mitten; the chest turning the shoulder forward 8 and leaning in 4, the head turned back by the same 8 so the face stays square to the viewer, level with a nod of 3: the arm straight out at shoulder height towards the camera, the fist at the body's edge from the front |
| Pointing across (R3-05) | `gesture.point_across`: shoulder 16 forward and 8 up, upper arm 10 up and 62 forward (its limit), elbow 6, the pointing mitten; the whole figure turned 28 from the hips (the feet in place), the spine and chest 8 further, leaning 4, the head to 50 in all, looking along the arm. The short arm cannot reach past the far side of the broad body as seen from the front; the turn and the gaze carry it |
| Pointing behind | upper arm 50 back, the pointing mitten |
| Both hands on the tummy | shoulders forward 16, upper arms 55 forward and 20 down, elbows 30 (the arms are too short to meet in front) |
| Elbow | 52, from the arm hanging |
| Head | turn 45 (plus neck 18), tilt 12 (plus neck 10), down 20 (neck 10), up 24 (neck 8) |
| Gills | flare 36 forward, the top gill 23 up and the low one 26 down, the middle one 8 up (the clip overshoots 1.12 times); lie back 24 |

**Limits of this figure.** The arms are short by design (R2-03: appeal
over reach), so a hand reaches only the head's middle with the shoulder
raised, and pointing high and the wave are done with a lean away from the
arm. The arm limits are where the mesh stops them: the broad head sits low
over the shoulders, so the upper arm meets its underside past 46 degrees
up (55 collides alone, R3-04 asked for 75) and the shoulder past 30. The
hanging arms lie close to the pear's sides, so the chest bends only 5 to
each side and turns 5, the spine bends and turns 6; tilting the head
towards a raised shoulder brings its underside onto the shoulder. The
tail's first bone swishes 20 and lifts 8 (its thick root meets the rump
beyond). In combination the neck does not pitch forward while it turns,
and the upper arm stays within 12 degrees up and back, or the arm meets
the head. Each gill and the tail end in an end node, so with VRM springs
both gill bones and the tail's last two bones swing.

## The butterfly

```sh
blender --background --factory-startup --python figures/butterfly/build.py -- \
    --kind own --out figures/out/butterfly
```

`--kind` picks one of ten wing patterns (own, monarch, morpho, swallowtail,
peacock, glasswing, emerald, emperor, sunset, orangetip). Each pattern is a
wing texture (1024 by 512, `wings.py`, painted into
`out/butterfly/textures/wing-<id>.png` when it is missing or older than
`wings.py`; `--repaint` forces it), a body texture (512 by 512,
`body-<id>.png`: the body's colour with a slightly deeper underside, the
collar, feet, feelers, the wing-root pad and the blush) and the wing set it
shows. Every body is pale and soft, chosen against its wings so the two
never fuse and the blush reads (R4-02, R4-03), and none is a beige-pink skin
tone, which made the figure read as a winged baby (R5-01): cream, butter,
pale mint, pale sky, or lavender only against the Purple Emperor's purple
wings. The cream and butter bodies deepen underneath towards gold
(`BUTTER`), never pink; the cool ones only darken. The wings' accent colours go
on the feet, feelers and collar (`pattern(..., accent=(feet, feelers,
collar, root))` in `build.py`):

| Pattern | Body | Feet | Feelers | Collar | Root pad |
|---|---|---|---|---|---|
| own | #FFF1C8 butter cream | #E96A80 | #1F5A68 | #D8F0EC | #F5B4A8 |
| monarch | #FFF6DA cream | #E8690F | #1C1820 | #FFC27A | #E9A26A |
| morpho | #D2E2FF pale blue | #2F7BEF | #0E1626 | #A9CCFF | #93B4EE |
| swallowtail | #FFF4C8 pale butter | #4C7BE8 | #1C1820 | #FFDF73 | #D9C894 |
| peacock | #FFF0C2 pale butter | #C8382E | #3B2420 | #F3D7A6 | #D99A8C |
| glasswing | #E2F0FA pale sky | #7A4A34 | #2A1A16 | #F1C7A2 | #B8C8D2 |
| emerald | #D2F5E4 pale mint | #1FB07E | #10181A | #8FE9C5 | #8CCDB2 |
| emperor | #E8DDFF lavender | #6B3FB8 | #231A2A | #C9B3F7 | #B5A0DE |
| sunset | #DCEEFF pale sky | #FF5E2E | #15121C | #93EBD0 | #A4B4C8 |
| orangetip | #DDF2D2 pale mint | #FF8A2A | #5A5F6A | #FFFFFF | #C8D8C4 |

The validator
checks one pattern of each wing set (`VALIDATE_KINDS`: own, swallowtail).
Sheets of its own: `review/patterns.png` (every pattern, three-quarter
front and back), `review/wings-back.png`, `review/gestures.png` (each
gesture front and three-quarter, and with the wings spread and folded) and
`review/walk-side.png` (the walk over a floor line).

**Shape** (R1-08, R2-04). A big chibi head on a small plush body. The head
is a quad sphere (no poles, so no shading crease where the feelers rise),
radii 1.00, 0.92, 0.95 kit, 54 % of the standing height to the top of the
head (1.84 of 3.38 kit; feelers and wings left out), sitting a little
forward over the body. It turns about a point 0.66 kit above its base, a
little below its middle (R3-06), so looking up swings the back of the head
back only a little and it clears the wings close behind it, and a turn
keeps the head in place over the body; the body's top, hidden inside the
head, is weighted to the head, so the head turns, nods and tilts over it
without new contacts. A
plump soft pear of a body (0.94 kit across the belly) with a soft pale
collar painted round its top under the head (a collar ring met the head
whenever it turned). Short plush arms in the family's tapered profile
(`family.plush_arm_radius`, `ARM_TAPER`: 0.195 round the upper arm easing to
0.135 at the wrist, about half again the family's, so the limbs sit in the
family's range against the head's width, R5-04; inside the body the tube
eases from a slimmer root, 0.17, so a shrug clears the head), out of the
body's side under the head at 1.30 kit, the family mitten at 1.20; at rest
they hang through the shoulder bone too and are held a little out from the
belly, the hands by the hips. Legs easing quickly from a plump thigh
(radius 0.178, R5-04) to a slim shin and ankle (0.132) over round feet. The
family face (`FaceSpec.family`) sized so it reads at 64 px with the wings in
frame: eyes 22 degrees out and a third larger than the family's
(`eye_s` 1.34, about a quarter of the head's height), the family mouth drawn
1.45 times wider and not taller (`MOUTH_WIDE`), two lashes on each upper lid
(they fold away under the lowered mood lid in sad, angry and relaxed, so a blink on
top of a mood still closes cleanly; they lie just above the family's blink
lids, `face.BLINK_LID_LIFT`, so the closed eye keeps them, R4-01). The
pointing gestures close the mitten with `handPointLeft` / `handPointRight`
(`family.HAND_POINT`); `review/gestures.png` shows each gesture with its
face (`GESTURE_FACE`). The mood lids take the
head's own colour under them (`uv.OnHead`). The default "own colours" is a butter
cream body (#FFF1C8, R5-01) with wings from coral rose near the body (#E96A80,
a narrower band than before, so a raised mitten shows against it)
through a pale dawn band (about #E2F0F0) and a light aqua (#8EC7CB) to a
luminous aqua field (#3C9EA6) and a soft teal rim (#1F5A68, darker than the
field but not near black), its colours `OWN_A`, `OWN_B` and `OWN_RIM` in
`wings.py` (R4-02).

**Wings** (R3-07). Four thin sheets, two bones each (`wing-fore.L.1`, `.2` ...),
hanging from `chest`. Seen from the front at rest the fore wings' visible
span is 2.4 widths of the head (5.2 kit). That is measured as a reviewer
measures it: the own pattern's cut-out outline (`std`), not the mesh, which
is grown past the wider `round` outline, through the front camera, where
the wings, about 0.8 kit behind the head, come out some 7 % smaller against
the head than in kit units. The fore wings hinge high and a little wide on
the back, rise above the head line (their tips level with the feelers'
tips), and are swept back only 22 degrees, so most of each fore wing shows
round the head from the front. The 64 px framing is set by the span (the
round wing mesh is wider than the figure is tall), so the span is as large
as keeps the eye at 7 px and the mouth at 6 px in the checks. The fore wing's
inner leading edge leans out from the root, so the back of the head clears
it when the head looks up. Two mesh sets on the same bones, each trimmed to its outlines
and shown by the patterns that use it: `wings-round` (the plain and round
outlines) and `wings-tailed`. Every pattern's own outline, tails included,
is cut out of the texture's alpha (a hard cut-out, glTF `MASK`, on all ten:
the glasswing's panes are cut clear, with its frame, veins and two thin
glints opaque, so nothing blends, sorts or dithers). In the texture each
wing's island is turned and packed with the other (`wings.PACK`, found by
`wings.pack_search`). Each wing lies in a plane through its hinge behind
the chest, on a small knob (R4-09) painted between the body's colour and
the wings' base (each pattern's root colour, so from the side and back it
reads as where the wings join, not as a hump or a dark blob): the fore wing tilted 15 degrees top-back, the
hind wing 24 degrees bottom-back and lower, and both swept 22 degrees back,
so from the side they fan apart into a V and show their faces. The bones'
local z is the fold hinge in that plane, the same letter for all four: `z`
-22 spreads the wings flat, +66 folds them upright and parallel over the
back; the fore wing hangs nearer
the middle and further back, so it folds inside the hind wing, and the hind
wing's top edge stays under the fore wing's lower edge so either folds or
spreads alone without crossing the other. The outer bone bends the outer
half softly (`z` -15 to 15; the hind wing's tip curls only 5 towards the
folded fore wing); it is not a spring: the clips and the drivers' `follow`
turn it. Wing spots have no highlight, and the peacock's fore marking is a
long flat blotch with a cream crescent on one side, no dark middle and no
ring, so no spot reads as an eye (R1-06); its edges are hard, a texel or
two, like the other patterns' marks (R4-08). Rims at small sizes (R2-11):
the own colours have no rim dots but a continuous pale scalloped lace inside
the rim (`wings.lace`), an even lighter line at 64 px and a lace edge from
128 px up; the monarch has one row of big dots instead of two, the morpho
fewer and bigger dots, each set on a continuous muted pale band of the
dots' width (`wings.rim_band`), so at 64 px dots and band melt into one
lighter line; the sunset's white edge is a continuous fine line that
thickens into dashes. The emerald, the purple emperor and the sunset have
lifted grounds (green #184C3C to #1F5E4A with a #5FE0A8 band, violet
#4A3888 to #6A55B8 with the white band kept, slate #2E3442 under the
sunset's stripes), so no pattern's wings are near black (R4-03).

**Clips.** The shared walk (`anim.Walk`), light and floaty: tiptoe steps
(the toe down through the swing), a high lift (39 mm), a soft bob and a
small bounce, upright (lean 2), the head nodding after each step, the arms
lifting out a little like wings (`arm_style="flap"`), the shared weight
shift from foot to foot (R3-10, the family's half strength), and the wings,
held 10 degrees behind rest, opening 8 on each push-off (`WALK.push_off`),
so they pulse from the front and never turn edge-on from the side. The
stride in figure.toml is measured from the clip at export. The idle
(`anim.Idle`) breathes the wings open and closed once a loop and, as its
accent (R2-14), flutters them in three quick small beats once a loop.
`wave` raises the right hand beside the head with the elbow bent, the
forearm swinging up beside the cheek, as the body leans away from it and
the face smiles (R3-03; pointing high instead is one straight diagonal arm
with the body stretched up on its toes and the head tipped back), the
wings on the low side folding up a little so their tips stay above the
floor, and waves three times with the forearm and hand.
`think` rests the mitten on the chin and cheek, the head tilted well into
it and lifted a little, and pats it (R1-35, R3-03). `wind-down` tips the head back while
the shared yawn holds (R3-02). `fly` leaves the floor on purpose
(`FLOOR_FREE`). The feelers are springs from their second bone on; clips
turn only `feeler.*.1`. Each feeler's points lie in one plane
(`rig.flat_chain`), its normal the chain's bend axis, so all three bones
share the same local x and their frames differ only by the curl about it
(R1-23); the curl is shared by the second and third joints, so no bone
turns more than about 50 degrees from the one before.

**Arm and head range**, with no clipping (left side terms; found by a
search over the arm's and the body's turns that keeps clear of the posed
head, body and wings and, for the raised hand, keeps the mitten outside the
head's outline from the front; R3-03):

| Gesture | Pose |
|---|---|
| Arms resting at the sides | shoulder down 10, upper arm 35 further down and 10 forward, elbow 22: the hands by the hips |
| A raised hand waving | shoulder up 12, upper arm 22 up and 16 back, elbow bent 45, forearm 15 further up, hand 15 up; the spine 8, chest 9, neck 4 and head 13 leaning away and the head turned 6 to the hand; forearm wags 8 and the hand 12 each way: the bent forearm beside the cheek, the mitten just outside the head's outline from the front |
| Hand at the cheek (`think`) | shoulder forward 5 and up 10, upper arm 15 up and 8 forward, elbow 34, forearm up 16, hand 16; head up 2, tilted 10 into the hand, turned 7; chest 7 forward; the clip's face looks up: the mitten at the chin and cheek |
| Pointing high (`gesture.point_high`, `TIPTOE`) | shoulder up 10, upper arm 20 up, straight, the pointing mitten tipped up 25; up on the toes (feet 30, hips up 0.07 kit); spine back 6, chest back 8, both leaning 8 towards the arm and turned 8 towards the target, neck back 3 and tilted 3 away, head back 18, tilted 8 away and turned 16 to the hand, looking up with a small "oh" on the gestures sheet: one straight diagonal out of the silhouette with the head looking up along it, unlike the wave's bent arm, smile and lean away. Higher, the short arm ends behind the big head from the front |
| Pointing across (`gesture.point_across`, R3-05) | shoulder forward 25 and up 4, upper arm 8 up and 76 forward, nearly straight; the whole figure turned 26 from the hips (the thighs turning back, the feet in place), the spine and chest 20 further, leaning 6, the head to 48 in all; the pointing mitten: the arm along the figure's own front, the mitten past the far side of the body as seen from the front |
| Pointing behind | upper arm 30 back and 34 down, under the wings; chest, spine and head turned |
| Pointing forward (`gesture.point_forward`, R4-04) | shoulder forward 12, upper arm 8 up and 58 forward, nearly straight; chest turned 8 and leaning in 6, the head turned back by as much so the face stays square to the viewer, level with a nod of 3; the arm straight out at shoulder height towards the camera, the pointing fist at the body's edge from the front |
| Pointing to the side | upper arm 6 below level |
| Both hands together in front | shoulders forward 10, upper arms 78 forward and 28 down, elbows 44 |
| Looking up | 38 degrees: head 20, neck 2, chest 9, spine 7, with a 40 degree turn and the wings at rest, spread or folded (R3-06) |
| Head | turn 40 (plus neck 15), tilt 15 (plus neck 5), down 20 (plus neck 10) |

**Limits of this figure.** Appeal comes before reach: the head is big and
the arms short, so a raised hand stays below the head's middle (about 0.12
head heights under it at best), and the tool's `reach.hand-above-head-centre`
fails on purpose. The upper arm rises 60 above level on its own (at 70 it
meets the head's side) and swings 76 forward, the shoulder shrugs 20 and
the knee bends 70 (64 in combination; the thicker limbs of R5-04 met the
head and the body further), the spine and chest bend
10 to each side; a hand beside the head at eye height would need arms
about twice as long. Each limit is clear on its own over the standing pose
(the tool's and the validator's test), and `LIMITS_COMBINED` in any mix.
8,954 triangles drawn (9,542 with both wing sets), 33 bones (19 humanoid, 8
wing, 6 feeler; and 2 end nodes in the `.vrm`), 3 materials, 4 primitives in
the file (3 drawn), a body and a wing texture per pattern and one face
atlas.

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
