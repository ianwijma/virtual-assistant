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
    materials.py     plain materials named by role
    anim.py          clips baked from pose functions into actions
    validate.py      skeleton, weights and clipping checks
    render.py        review sheets (EEVEE, montage with numpy)
    export.py        VRM 1.0, VRM Animation and glTF export with the VRM Add-on
    pipeline.py      the steps: build, validate, render, export
  bee/
    build.py         the bee: proportions, parts, kinds, accessories, poses, clips, limits
    figure.toml      the bee's manifest (draft)
  out/               generated, not in git (see .gitignore)
    bee/bee.blend    the built model, every part and clip
    bee/bee.vrm      the model, VRM 1.0
    bee/bee.glb      the model with every clip on every bone (extra bones too)
    bee/clips/*.vrma each clip as VRM Animation (humanoid bones only)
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

Times on the development machine: build 1 s, validation of all seven kinds
about 50 s (1,666 poses), all renders about 12 minutes, export a few seconds.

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
the stinger from `hips`. `rig.EXTRA_NAME` is the rule as a regular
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

**Materials** are plain Principled materials named by role: `body`,
`stripe`, `tail`, `limb`, `feeler`, `stinger`, `face-patch`, `ruff`,
`face-dark`, `face-light`, `tongue`, `blush`, `wing`, `wing-vein` and the
accessories' own. No style is baked in. Options change these colours by
name.

**Expressions** are shape keys named after the VRM presets: `happy`,
`angry`, `sad`, `relaxed`, `surprised`, `aa`, `ih`, `ou`, `ee`, `oh`,
`blinkLeft`, `blinkRight`, `lookUp`, `lookDown`, `lookLeft`, `lookRight`;
VRM's `blink` binds both blink keys, `neutral` binds none. Closed-eye
expressions (happy, relaxed) block blinking; mood expressions blend the
speaking mouth.

**Gaze** is VRM look-at by expression, not by eye bones. The eyes are
painted on the head: a bone would turn them about a point inside the head
and lift them off its surface, or sink them in. The look shapes move each
eye over the surface instead, re-projected onto it, so they stay painted
on. `face.py` builds every face shape the same way.

**Body shapes.** The kinds differ in body proportions by two shape keys on
the body and everything lying on it: `body-slim` (honey bee, and partly
the carpenter, orchid and blue-banded bees) and `body-round` (the two
bumblebees, fatter in front than behind). The skeleton never changes.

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

Expected extensions: a tail or gill chain is a `tube` weighted with
`chain`; patterned wings need a UV map and a texture per pattern, which
`geom` does not make yet (a wing outline per pattern can be its own
option group, as the bee's wing sets are); a figure whose head is not an
ellipsoid needs its own `HeadSurface`.

## Known limits

- **Arms are short and the head is big.** The hands cannot reach the
  chin or cross over the belly; the arms cannot rise above 35 degrees, and
  the head tilts at most 8 degrees in all. These are in `LIMITS`.
- **Kinds keep one head and one size of limbs.** The concept's honey bee
  has a slightly smaller head and the bumblebees thicker arms; here only
  the body and the wings change.
- **Budgets.** One kind with no accessory is 10,200 triangles (the
  proposed budget in rendering.md is 10,000); the file with every option
  holds 21,300, of which only one kind's parts are drawn. 30 bones. There
  are 20 materials and 16 meshes (the figure and one per option group),
  against rendering.md's three materials; the roles could later share a
  palette texture or the mask that figure-data.md proposes.
- **Body shapes are an addition.** character-control.md lets an option
  change colours, textures and shown parts only. The bee's kinds also set
  the `body-slim` / `body-round` shape keys; figure.toml marks this.
- **VRM Animation carries humanoid bones only.** Wing, feeler and stinger
  motion of each clip is in `bee.glb` (part tracks) and described as
  drivers in figure.toml; `buzz.vrma` holds only the standing pose.
