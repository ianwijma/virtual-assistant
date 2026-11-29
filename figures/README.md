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
    build.py         the butterfly: proportions, wings on hinges, patterns, face with lashes, poses, clips, limits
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
a step without `build` opens `out/bee/bee.blend` instead. Other options:

| Option | Does |
|---|---|
| `--kind`, `--accessory` | The choice shown in the saved `.blend` (the default kind and no accessory). The export always holds every choice |
| `--validate-kinds own,honey` | Check only these kinds (all seven by default) |
| `--only turnaround,kinds` | Render only these sheets: turnaround, kinds, accessories, expressions, face-inbetweens, small-sizes, stress, clips, wire, and a figure's own (the bee's gestures, walk-side) |
| `--quick` | Fewer stress views |
| `--scale 0.6` | Render tiles smaller, for quick looks while iterating |
| `--debug-glb` | Also write `<id>.glb`, every clip on every bone as plain glTF, for review. Nothing reads it |

Times on the development machine (the bee): build 1 s with its textures
painted, validation of all seven kinds about 170 s (5,145 poses, 2,660 of
them the combined limits), all renders about 25 minutes, export with its
thumbnail under a minute.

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
primitive per material; parts shown per choice (ruff, stinger, wing sets,
accessories) are their own meshes using the same materials. The bee: 3
materials, 11 primitives in the file, 4 or 5 drawn. The face mesh's parts
sit on their atlas cells by `uv.by_material`; its lids (below) use the
body texture at the head's colour round each eye. Roughness is the
family's one value (`materials.ROUGHNESS`, 0.6), no specular extension.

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
and at 35 degrees. Sad and angry lower a lid of the head's colour over an
open eye (`FaceSpec(lids=True)`, `face.lid_shapes`) instead of cutting the
eye, so a blink still closes the eye under them. Overrides (R1-17): no
expression mutes the mouth (`overrideMouth` none: the visemes only ever
open the neutral mouth, so they add onto every mood's mouth); only the
closed-eye happy and relaxed block blinking. Each `body-*` shape key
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
   an arm where it enters the body. Outside its joint, a joined pair may
   still graze (sink less than 0.025 kit units, about 7 mm), such as an
   upper arm lying against a round belly. Hidden contacts, where both
   triangles lie inside a third closed part, do not count.
4. **Combined limits** (R1-24): `LIMITS_COMBINED` at the corners of each
   group of joints that move together (`COMBINED_GROUPS`: shoulder, upper
   and lower arm; spine, chest, neck and head; the legs; an arm with the
   head), every axis at one end or the other at once (groups of up to
   seven axes) and every pair of axes at its four corners, through the same
   clipping test.
5. **Floor:** no clip but those in `FLOOR_FREE` (a hover) puts any part
   more than 1 mm below the floor; for the walk, the lowest point of each
   foot, how high a swinging foot clears the floor, and the stride and
   cycle (`walk:` in validation.txt).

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
`radius=family.arm_radius` (0.13 at the shoulder to 0.11 at the wrist);
legs 0.11 to 0.12.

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
light steps (higher `lift`, more `bob`, a wing flutter in `extra`). In
figure.toml: `walk = { loops = true, stride = <WALK.manifest()["stride"]>,
cycle = <...["cycle"]> }` (validation.txt prints both). Add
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
standing without the feelers); the belly 10 % wider; the shoulders out at
the chest's side (the joint 0.62 kit from the middle), the arms thick
(radius 0.13 to 0.11) and long enough that a raised hand passes beside
the head; legs of 0.46 kit with a foot shorter than the shin, so a walk
reads; the head pivots under the back of the head, and the neck and chest
share looking up. The wing hinge sits high on the back under the neck,
the fore wings raised 10 degrees, so the wings frame the head; the hind
wings sit 4 mm behind the fore wings and never cross them. Measured on the
built model (BVH overlap with the head and the face):

| | |
|---|---|
| Head share of the standing height | 0.53 |
| A straight arm raised beside the head (the shoulder taking 12) | 68 degrees above level, clear |
| Highest hand clear of the head | 14 mm above the head's middle |
| Looking up (head 18, neck 8, chest 8) | 34 degrees, clear |

Gestures (left side terms; `review/gestures.png`):

| Gesture | Pose |
|---|---|
| Arms resting at the sides | upper arm 64 below level, 8 forward; elbow 14 |
| A raised hand waving | shoulder up 10, upper arm 46 up, forearm 32 further up: the hand beside the head, above its middle |
| Pointing high | shoulder up 12, upper arm 56 up and 8 forward, head up 18 (neck 8, chest 6) |
| Hand under the chin (`think`) | shoulder forward 15, upper arm 40 up and 80 forward, elbow 80, forearm turned 40, hand 20: the hand 1.5 cm under the chin; head tilted towards it, turned a little away and up; the hand pats 3 degrees |
| Pointing forward / to the side / across / behind | upper arm 88 forward / level / 95 forward with the shoulder 25 / 35 back |
| Both hands held together in front | shoulders forward 22, upper arms forward 62 and down 44, elbows 62 |
| Head | turn 40 (plus neck 15), tilt 15 (plus neck 5), down 20 (neck 10, chest 10), up 18 (neck 8, chest 8) |

**Clips.** The walk is `anim.Walk`: two steps in 0.6 s, the figure moving
0.186 m a cycle (`stride`), each swinging foot 21 mm clear of the floor,
no foot ever below it, the hips lowest at each contact, the chest swaying
5 degrees towards the planted foot and the arms swinging 24
(`review/walk-side.png`, over a floor line). The idle is `anim.Idle`: two
breaths of the chest (3 degrees) and spine (2) and one shift of weight
from foot to foot (1 cm of the hips, both feet planted) in 4 s, the head
lagging the chest by a quarter cycle and tilting 3 degrees. Wing beats run
at 5 a second with a 30 degree swing (R1-20): 6 frames a beat at 30 fps
and a third of 15 fps, so it never strobes or runs backwards; a blur card
would need a fourth primitive and a way to show and hide it by beat rate
that glTF does not have, and the renderer can add a blur as a style pass
later.

**Kinds** keep one head and one set of limbs; the body shapes and the
textures change. The honey bee is amber with brown stripes and dark legs,
apart from the own colours (yellow and slate). The dark kinds' face patch
has a soft edge with a slightly darker bevel, painted. The crown is about
330 triangles, the pollen baskets 60 % larger.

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
