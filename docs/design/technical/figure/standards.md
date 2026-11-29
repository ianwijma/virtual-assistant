# Standards and portability

Which published standards a figure's files follow, what lives only in our
own files, how poses and clips are stored so that any engine can play
them, and whether Rust can draw the figure in every client. Part of
[the figure framework](README.md).

Status: draft. Every section headed "Proposal" is written for the owner
to review and is not decided. The checks below were run on 29 November
2026, on the bee, the axolotl and the butterfly as exported that day, and
run again the same day after the export was fixed (the axolotl from a
scratch export of its model as it then stood).

## Design

- **The scripts in `figures/` only make the models.** Python and Blender
  run on the build machine. Nothing in Python runs on a device. A device
  reads only the exported files and the manifest. See
  [the figures folder](../../../../figures/README.md).
- **Rendering and posing are done in Rust,** or by another front end
  where Rust cannot draw inside a platform's app. So the models and their
  poses follow published standards that any implementation can read.
- **If another engine draws, the posing still comes from the Rust core.**
  The `figure` crate works out the bones and the face's weights each
  frame and hands them to whatever draws. (To confirm.)

## What a figure is, in standard terms

| File | Standard | What it holds |
|---|---|---|
| `<id>.vrm` | glTF 2.0 binary (GLB) with `VRMC_vrm` 1.0 and `VRMC_springBone` 1.0 | Bones, skin, meshes, morph targets, materials, the default texture; the humanoid bone map, expressions, look-at, the licence in VRM's meta; the springs |
| `clips/<name>.vrma` | GLB with `VRMC_vrm_animation` 1.0 | One clip: rotations of the humanoid bones and the movement of the hips |
| `<id>.glb` | Plain glTF 2.0 | The model again, with every clip on every bone, the extra bones too. A build output |
| `figure.toml` | Ours | Tags, states, options, drivers, limits and facts about the clips |
| `textures/*.png` | PNG | The butterfly's wing patterns that are not the default |

**Conventions, in the standards' terms.** Metres. +Y up. The figure faces
+Z and its left hand is on +X, as VRM 1.0 asks. It stands on y = 0. The
rest pose is VRM's T-pose. Nodes carry their bone's name, such as `hips`
or `wing-fore.L.1`. Morph targets are named in `mesh.extras.targetNames`:
a convention of Blender and three.js, not part of glTF itself.

## The checks, 29 November 2026

**Tools,** all run in a scratch directory, none from our own scripts:

| Tool | Version | What it checks |
|---|---|---|
| Khronos glTF Validator | 2.0.0-dev.3.10 (npm `gltf-validator`, the latest tag) | Core glTF 2.0. It does not check VRM's extensions |
| A Python reader using only the standard library | | Parses each GLB's JSON and binary chunks: nodes, rest transforms, skins, morph targets, animations, extensions |
| Rust, the `gltf` crate | 1.4.1, rustc 1.100.1 | Opens every file; reads VRM's extensions as raw JSON through its `extensions` feature |
| three.js with three-vrm and three-vrm-animation | three r187, three-vrm 3.6.0 | Reads the VRM and VRMA files under Node, without WebGL; plays the clips; sets expressions and gaze |
| gltf-transform | 4.5.1 | `inspect` on every file |

**The validator, per file, after the fixes:**

| Files | Errors | Warnings | Infos |
|---|---|---|---|
| `bee.vrm`, `axolotl.vrm`, `butterfly.vrm` | 0 | 0 | 2: `VRMC_vrm` and `VRMC_springBone` cannot be validated |
| `butterfly.glb`, written with `--debug-glb` | 0 | 0 | 2: the two end nodes are empty |
| 38 `.vrma` files (12 bee, 12 axolotl, 14 butterfly) | 0 | 0 | 6 to 9: `VRMC_vrm_animation` cannot be validated, and the empty end and expression nodes |

Before the fixes the `.glb` files warned that a skinned mesh was not at
the root, and the butterfly's files had 9 primitives with UVs no texture
used. No Khronos tool checks VRM's extensions; three-vrm and the VRM
Add-on's own check (no errors, no warnings) did that.

**The readers:**

- **Rust, `gltf` 1.4.1: all 41 files open** (3 models, 38 clips). It reads
  the VRM data as raw JSON: 19 humanoid bones, 18 preset expressions,
  look-at by expression, 2, 7 and 2 spring chains, each with the hips as
  centre and both collider groups, and the two colliders, a sphere and a
  capsule; in the clips, the lookAt node.
- **three-vrm under Node: every file loads and plays.** Each figure has
  19 humanoid bones, 18 preset expressions (the bee also `bodySlim` and
  `bodyRound`) and look-at by expression. The look-at origin lies between
  the painted eyes' centres, to the millimetre: 0.575, 0.570 and 0.603 m
  up. Setting `happy` and `aa` moves the morph weights. A target to the
  left gives `lookLeft` 1. Every `.vrma` becomes a clip on its own figure,
  and also on the other two: the bee's wave plays on the axolotl. Each
  clip's part animation from the `.vrm` plays with it on the same mixer,
  has the same length, and has no track on a humanoid bone. The faces
  play from the clips: `think` gives `lookUp` 0.6 or 0.7, `asleep`
  `blink` 1, `wind-down` `aa` 1 and `blink` 0.85 at its middle. The
  springs turn 6, 15 and 6 joints; shaking the head for two seconds, no
  swinging joint came nearer than 68 mm to the head's collider. It needed
  one line of shim for the browser's `self`, and textures do not decode
  without a browser.
- **gltf-transform reads every file** and reports VRM's extensions as
  unknown and optional.
- **The same clip played two ways,** before the fixes: the `.glb`
  animation on its own nodes and the `.vrma` through three-vrm gave the
  same bones at the first frame, then drifted by up to 30 mm in a fast
  wave, as the `.glb` clips started at 1/30 s. All clips now start at 0.
- **Not tried:** Filament, Godot, Bevy with bevy_vrm1, UniVRM.

**What the files hold:**

| | Bee | Axolotl | Butterfly |
|---|---|---|---|
| Humanoid bones | 19: VRM's 15 required, chest, neck and both shoulders | 19 | 19 |
| Extra bones | 11: four wings of one bone, two feelers of three, a stinger of one | 16: six gills of two, a tail of four | 14: four wings of two, two feelers of three |
| End nodes of spring chains | 2 | 7 | 2 |
| Joints in the skin | 32: the bones and the end nodes | 42 | 35 |
| Meshes, primitives | 16 meshes (the figure and one per option group), 26 primitives | 1, 11 | 1, 10 |
| Triangles in the file | 22,344, of which about 10,200 are drawn for one kind | 9,948 | 9,476 |
| Materials, textures | 13, none | 11, none | 10, one (the default pattern) |
| Expressions | 18 presets on 16 face shapes; `neutral` binds none; custom `bodySlim` and `bodyRound`, each on the 8 meshes it moves | 18 presets | 18 presets |
| Springs | 2 chains (feelers), 6 joints turn | 7 chains (gills, tail), 15 joints turn | 2 chains (feelers), 6 joints turn |
| Colliders | A sphere in the head, a capsule along the body | The same | The same |
| Constraints, spring limits | None | None | None |
| Material type | Plain glTF PBR; no MToon yet | The same | The same, the wings cut out (`MASK`) |
| Size of the `.vrm` | 1.4 MB, was 2.8 MB, with sparse morph targets and the part tracks | 0.9 MB, was 2.4 MB | 1.5 MB, was 3.0 MB |
| Clips | 12 `.vrma`, 12 part animations in the `.vrm` | 12, 12 | 14, 14 |

- **Coordinates and rest pose are right.** The eyes lie at +Z, about 0.25
  m in front of the head bone. The hands lie on ±X at shoulder height and
  the legs hang straight. The meshes touch y = 0. All scales are 1.
- **The meta is complete:** name, authors, the VRM licence URL,
  commercial use by companies, changes and passing on allowed, credit
  required, and CC BY-SA 4.0 as the other licence.
- **The `.vrma` files** hold the 19 humanoid bones, rotations, and the
  hips' movement, at 30 frames a second, and the clip's face: expression
  tracks, and the gaze as the lookAt node's rotation. A pose, such as
  `listen` or `stand`, is a clip of one frame.
- **The part animations in the `.vrm`** hold the extra bones only, a
  rotation track each, from 0 and as long as the `.vrma`. The `.glb` is
  no longer written unless asked for.

**Problems found,** and what became of them:

1. **The look-at origin was at the feet:** `offsetFromHeadBone` had its
   height negative. Fixed: it is now worked out from the eyes.
2. **The `.glb` clips were one frame late** against the `.vrma` clips.
   Fixed: every clip starts at 0.
3. **A chain's last bone never swung.** Fixed: each chain ends in an end
   node.
4. **No colliders.** Fixed: a sphere in the head and a capsule along the
   body, in every spring's collider groups.
5. **The `.vrm` stored morph targets in full.** Fixed: sparse.
6. **The butterfly's wing material carried the build machine's path.**
   Fixed; no file holds `/home/` now.
7. **The VRM Add-on 4.10.5 writes a VRMA's gaze as a moving target's
   translation,** where VRM Animation 1.0 defines the lookAt node's
   rotation; three-vrm rejects the file. Worked round: the export writes
   the rotation itself. Its option to write glTF animations into the
   `.vrm` writes every bone, humanoid ones too, from 1/30 s; the export
   copies in the extra bones' tracks instead.
8. **The `.vrma` bones have other local axes than the `.vrm` bones.** In
   the clip files the hips are turned 90 degrees about x and the spine
   runs along -z. VRM allows this. A reader must carry a clip over
   through the rest poses in world space, as three-vrm does; copying
   local rotations by bone name gives a wrong pose.

## What is standard and what is ours

| What | Where it is now | A standard that could carry it | Who supports that standard | Recommendation |
|---|---|---|---|---|
| Bones, skin, meshes, morph targets, materials | `.vrm` | glTF 2.0 | Every reader | Standard already |
| Bone map, expressions, look-at, licence | `.vrm` | `VRMC_vrm` 1.0 | three-vrm, UniVRM, bevy_vrm1, the VRM Add-on | Standard already. Fix the look-at origin |
| Springs | `.vrm`; the axolotl's manifest repeats them | `VRMC_springBone` 1.0 | The same | Keep them in the `.vrm` only. Drop the copy in the manifest |
| Limits on swinging parts | Not built | `VRMC_springBone_limit` 1.0, marked complete | The VRM Add-on 4.10.5 writes it; three-vrm 3.6.0 reads it | Use it when the butterfly's wing tips swing |
| The toon material | Not built; plain PBR now | `VRMC_materials_mtoon` 1.0 | The VRM Add-on writes it; three-vrm reads it; our renderer would implement it | Use it once the style is chosen |
| Humanoid clips | `.vrma` | `VRMC_vrm_animation` 1.0, marked complete | three-vrm-animation (checked); UniVRM, bevy_vrm1 | Standard already |
| Part motion of a clip | `.glb` | glTF animations | Every reader | Move it into the `.vrm`. See the pose proposal below |
| The face of each state | Manifest, `[state-faces]` | Expression tracks in the state's `.vrma` | The VRM Add-on writes them; three-vrm plays them | Move it into the clip |
| The bee kinds' body shapes | Morph targets on 9 meshes; the manifest's `shapes` | VRM custom expressions, such as `bodySlim` and `bodyRound`, each binding all 9 meshes | Every VRM 1.0 reader | Move: a choice then sets an expression by name |
| Which parts a choice shows | Manifest `show` and `optional`, by node name | `KHR_node_visibility`, ratified | Blender 5.3's exporter does not write it; three.js and the `gltf` crate do not read it; gltf-transform does | Keep ours. Node names are standard; revisit when readers catch up |
| Colours of a choice | Manifest `colours`, by material name | `KHR_materials_variants`, ratified | Blender's exporter writes it; the VRM Add-on does not; the `gltf` crate and gltf-transform read it; three.js only through a plugin | Keep ours. Colours are set freely, the mask needs them, and the add-on cannot write variants |
| Wing patterns | `textures/`, named by the manifest; the default inside the `.vrm` | `KHR_materials_variants`, a material per pattern | As above | Keep ours. Only the chosen texture is loaded; ten in one file would add about 5 MB |
| Opacity of a choice | Manifest `alpha` | `KHR_materials_variants` | As above | Keep ours, with the colours |
| Drivers | Manifest | None fits. `KHR_animation_pointer` animates stored values, not computed motion; `KHR_interactivity` could, but nothing we use reads it | | Keep ours. State the axes in the file's terms, below |
| Joint limits | Manifest `[limits]`, in Blender's axes | None for ordinary bones in glTF or VRM. Spring limits cover springs only; node constraints make a bone follow another | | Keep ours. State the axes in the file's terms, below |
| Stress poses, allowed contacts, the clipping check | Python only | None needed | | Keep them in Python. They test the build and never ship |
| Facts about a clip: loops, channels, drivers it sets | Manifest `[clips]` | None. glTF has no loop flag; `extras` would carry one but means nothing to other readers | | Keep them in the manifest. Drop `frames`, which the file already gives |
| Gaze range, mouth shapes | Manifest `[look]`, `[mouth]` | VRM's look-at range maps and vowel presets | Every VRM reader | Drop the copies; read them from the `.vrm` |
| Tags, states, options, depth, how it moves | Manifest | None. These are ours by nature | | Keep |
| Material roles | Material names, and `extras` with a role, a colour and a path | Names are glTF; `extras` mean nothing to others | | Keep the names. Drop the path |
| Licence | VRM meta and the manifest | VRM meta; `KHR_xmp_json_ld` for plain glTF readers, which Blender does not write | | Keep both, and keep them in step |

**Axes in the file's terms.** The two figures' manifests use different
axes: the bee's drivers name the bone's own axes, the axolotl's the
figure's rest space in Blender. A reader should not need to know
Blender. Proposed:

- **Extra bones** use the node's own local axes as stored in the `.vrm`.
  Any glTF reader has them.
- **Humanoid bones** use VRM's normalised frame: each bone at rest has no
  rotation, +Y up, +Z forward, +X to the figure's left. That is the
  space VRM Animation's clips are carried over in.
- **Degrees from the rest pose,** the right side mirrored, as now.

## Proposal: how poses and clips are stored

| Way | Files a figure | Who can play it | On our other figures | Parts | Face |
|---|---|---|---|---|---|
| 1. Plain glTF animations in the model file | 1 | Every glTF reader: Filament, three.js, Bevy, Godot, the `gltf` crate | Only while the bones' rest rotations match; never on an imported figure | Yes | Morph weights only, not VRM's expressions. three-vrm overwrites tracks on humanoid bones with its own pose |
| 2. Animation-only GLBs, matched by node name | 1 and one a clip | Readers that bind tracks by name | As 1 | Yes | As 1 |
| 3. VRM Animation for the humanoid and the face, glTF animations in the model file for the parts | 1 and one a clip | VRM readers carry the humanoid over; any glTF reader plays the parts | Humanoid: yes, checked. Parts belong to one figure anyway | Yes | VRM's expressions |
| 4. VRM Animation only, the parts by drivers | 1 and one a clip | VRM readers, and our drivers | Yes | Only what a driver can describe | VRM's expressions |

Today's files are way 3, with the parts in a separate `.glb`.

**Recommended: way 3, tidied.**

- **A clip has one name.** Its humanoid bones and its face are in
  `clips/<name>.vrma`. Its parts are a glTF animation of the same name
  inside `<id>.vrm`, holding only the extra bones. The VRM Add-on writes
  glTF animations into the `.vrm` with an advanced option. Both start at
  0 and have the same length.
- **A pose is a clip of one frame.** `stand` and `listen` already are.
- **The face of a state is in its clip,** as expression tracks: the eyes
  up while thinking, closed while asleep.
- **Drivers stay as proposed in [figure data](figure-data.md):** motion
  computed at run time, on the parts layer of [animation](animation.md).
  They are not a way to store a pose.
- **The separate `.glb` is not shipped.** It can stay as a build output
  for review.

**Why:**

- **Each standard carries what it defines.** Nothing is invented, and
  nothing is stored twice.
- **Humanoid clips play on any VRM figure,** including imported ones, as
  [character control](../voice/character-control.md) wants for its
  library of shared clips. A wing track never fits another figure, so
  storing it with the figure costs nothing.
- **Any glTF reader plays the part tracks,** and any VRM reader the
  humanoid and the face.
- **Few files:** the model, and one small file a clip (9 to 46 KB).

**Carrying a clip over.** A reader turns each rotation into the
normalised frame through the rest poses in world space: the parent's
rest rotation, times the key, times the inverse of the bone's own rest
rotation. The hips' movement is scaled by the ratio of the two hips'
heights. This is what three-vrm does, and what the `figure` crate must
do. All three figures have their hips at 0.12 m.

**Between our three figures,** a clip plays, but their reach differs:
the bee's arm rises 50 degrees above level, the axolotl's 34. A
clip made for one may pass through another's head. Each figure keeps
its own clips first, and the check tool's movement test runs on any
shared clip.

## Proposal: drawing on each client

How the picture gets to the screen, per client in
[the clients design](../clients/README.md). Checked on 29 November 2026
from each project's repository, documentation and issue tracker.

| Client | How wgpu draws there | Verdict | Main risks |
|---|---|---|---|
| Desktop, Slint 1.19.1 | Slint's `unstable-wgpu-30` feature hands over its own wgpu device; the figure is drawn into a texture shown as an image, with the FemtoVG-on-wgpu or Skia renderer. Slint's `wgpu_texture` example does this | Likely | The interface may change in a minor release and follows wgpu's major versions. Slint's wgpu renderers leave out OpenGL unless it is asked for explicitly, so Linux uses Vulkan. Open issue 13203: an app's texture is blended as not premultiplied on Skia, which matters for the figure's transparent edge |
| Android, Compose over UniFFI | A `SurfaceView` (in Compose, `AndroidExternalSurface`) hands its surface over JNI; Rust calls `ANativeWindow_fromSurface` and makes a wgpu surface from the window handle. jinleili/wgpu-in-app (MIT, wgpu 30, October 2026) does exactly this; ruffle-android pairs Compose screens with a player on wgpu 30 | Feasible with Vulkan; risky on an old tablet with only OpenGL ES 3.0 | wgpu's OpenGL ES is "best effort", with open issues 8937 (a crash on Mali), 11115 (textures lost without `buffer_storage`, as on old devices) and 8686 (no adapter on some OpenGL ES 3.0 chips). The surface must be dropped when Android destroys it and made again; Bevy's issue 25682 shows the trap. The emulator's Vulkan has a crash whose fix is not released; the emulator can be started without Vulkan |
| iOS, SwiftUI, later | A `CAMetalLayer` from Swift, handed to wgpu as a Core Animation layer. wgpu-in-app covers iOS | Likely | The iOS Simulator is not supported (issue 7057), so testing needs a device |
| Browser: voice page, admin panel, later | wgpu compiled to WebAssembly, with its `webgpu` and `webgl` features | Likely | WebGPU is on by default in Chrome on Windows, macOS and Android 12+, in Safari 26, and in Firefox on Windows and Apple Silicon; not in Firefox on Linux or Android, and only on some Linux graphics chips. So WebGL2 stays needed. Vello reports that wgpu's WebGL path alone adds about 3 MB |

**Glass over the figure.** Compose has two surfaces:
`AndroidExternalSurface` lies apart from the window, like a
`SurfaceView`, and `AndroidEmbeddedExternalSurface` lies inside it, like
a `TextureView`. Only the second can be blurred by the app's glass. This
adds to the open question on glass in [rendering](rendering.md).

## Proposal: if our own renderer costs too much

Each of these reads the same `.vrm` file.

| Engine | Licence | Gives for free | Costs | Can the Rust core feed it the pose? |
|---|---|---|---|---|
| Filament 1.81.0 (Google) | Apache 2.0: fits GPLv3 hardware that is sold | Android, iOS, desktop and the web; OpenGL ES 3.0, Vulkan, Metal, WebGPU, WebGL2; glTF with skins and morph targets | No VRM, no MToon, no outline, no springs: a toon material of our own in its material language. About 5.8 MB of native libraries on Android (arm64, uncompressed) | Yes: `setBones` and `setMorphWeights` take plain arrays each frame; up to 256 bones and 256 targets |
| three.js with three-vrm, in a web view | MIT | Everything VRM: MToon with outlines, springs, expressions, VRM Animation | A web view per figure; Slint has no web view, so the desktop needs another way; each frame crosses from Rust to JavaScript unless the `figure` crate runs there as WebAssembly; speed on an old tablet's web view unknown | Yes: bone rotations and `morphTargetInfluences` |
| Bevy 0.20.1 with bevy_vrm1 0.11.1 | MIT or Apache 2.0 | VRM, springs, look-at, VRM Animation; Slint can host it on the desktop | A whole engine; bevy_vrm1 calls itself early. It draws through the same wgpu, so it does not lower the Android risk | Yes, as components |
| Godot 4.7.2, with godot-vrm | MIT | VRM with MToon and springs | LibGodot is for desktops only; on Android one instance per process; about 71 MB of native library | Yes, through its skeleton and blend shapes, with much glue |
| SceneKit, RealityKit, Android's SceneView | Platform terms; SceneView Apache 2.0 | Little for VRM. SceneKit is in maintenance mode; RealityKit centres on USD; SceneView is built on Filament | Two code paths, one per platform | Partly |

**"Logic in Rust, drawing by another engine" is a sound fallback.** glTF
fixes the order of a skin's joints and of a mesh's morph targets, so the
Rust core can hand any engine an array of joint matrices and an array of
weights each frame, with no mapping of our own: for 35 bones about 2 KB.
The engine must draw a skinned, morphing glTF, take bones and weights
from outside, and leave its own animation off. What stays costly is the
toon material and the outline, which every engine except three-vrm and
godot-vrm lacks.

**Recommended:**

- **Keep our own renderer on wgpu,** as proposed. Desktop, iOS and the
  web look sound. The risk sits on Android tablets with only OpenGL ES
  3.0.
- **Filament is the fallback, not Bevy.** It runs on OpenGL ES 3.0 and on
  every platform, is small, and takes bones and weights from outside.
  Bevy draws through the same wgpu, so it would not help where the risk
  is. This changes the fallback named in
  [character control](../voice/character-control.md).
- **The `figure` crate stays the same either way.** The renderer sits
  behind a narrow interface: a pose in, a picture out. Then a switch
  touches only `figure-render`.

## Proposal: two experiments that settle it

1. **The axolotl on an old tablet.** A Compose screen with a surface,
   both kinds, and wgpu drawing the axolotl skinned and morphing, lit
   plainly. Run it on the reference tablet forced to OpenGL ES 3.0, on a
   phone with Vulkan, and on the emulator. Send the app to the background
   and back, and turn the screen, twenty times. Pass: it draws right,
   survives every change, and takes under 8 ms a frame. If only OpenGL
   ES fails, draw the same file with Filament, fed by the same pose. About
   two days.
2. **The axolotl in Slint.** Slint's `wgpu_texture` example, drawing the
   axolotl into Slint's texture with a transparent background, on the
   owner's Pop!_OS machine and on the development virtual machine. Pass:
   the edge blends right and it keeps the speed targets of
   [the desktop](../clients/desktop.md). About half a day.

## Verified and assumed

Verified on 29 November 2026, by running the tools above on the
exported files:

- Every `.vrm`, `.glb` and `.vrma` passes the Khronos glTF Validator
  without errors. No Khronos tool checks VRM's extensions.
- The `gltf` crate opens every file and reads VRM's extensions through
  its `extensions` feature. three-vrm loads every model and plays every
  clip without WebGL, also on the other figures. gltf-transform reads
  every file.
- The problems listed above, and that the fixes hold: the look-at origin
  between the eyes, clips from 0 of one length, swinging chain tips,
  colliders, sparse morph targets, no machine path, the gaze and faces in
  the clips, the part tracks in the `.vrm` on extra bones only. Not fixed,
  as VRM allows it: the other axes of the clip files.

Verified on 29 November 2026, from specifications and source:

- VRM 1.0: the model faces +Z, stands on y = 0, arms along X, uniform
  positive scale; `offsetFromHeadBone` is in the head's space; the meta
  requires a name, authors and the VRM licence URL. VRM Animation:
  humanoid bones, expressions in a node's x translation, a look-at node;
  the hips alone may move; no scale; nothing defined for other nodes;
  three-vrm-animation reads only the humanoid, expression and look-at
  tracks. From vrm-c/vrm-specification and three-vrm's source.
- `VRMC_springBone_limit` and `VRMC_springBone_extended_collider` are
  marked complete; three-vrm 3.6.0 reads both; the VRM Add-on 4.10.5
  writes both, and MToon and node constraints. The add-on has no code
  for `KHR_materials_variants`. It can write glTF animations and sparse
  morph targets into a `.vrm` as advanced options; its own note says
  sparse morph targets cannot be read by UniVRM 0.115 or older. From the
  add-on's source.
- `KHR_node_visibility`, `KHR_materials_variants`,
  `KHR_animation_pointer`, `KHR_interactivity` and `KHR_xmp_json_ld` are
  ratified. From Khronos's list of extensions.
- Blender 5.3's glTF exporter writes `KHR_materials_variants` and
  `KHR_animation_pointer`, and has an option to start every clip at 0;
  it does not write `KHR_node_visibility`. From its source.
- three.js reads `KHR_materials_variants` and `KHR_animation_pointer`
  only through plugins named in its loader. The `gltf` crate 1.4.1 has
  `KHR_materials_variants`, and neither of the other two.
- Khronos's own extensions for characters, `KHR_character` and its
  expressions, are still being written with the VRM Consortium; none is
  ratified. From the Metaverse Standards Forum's slides of July 2026.
- The facts on wgpu, Slint, Filament, Bevy, Godot and the browsers in
  the two proposals above, from their repositories, documentation and
  issue trackers.

Assumed:

- That Filament's glTF loader and UniVRM read our files. Neither was
  run.
- That the development virtual machine can run Vulkan in software for
  the Slint experiment. Not checked.
- That a web view on an old tablet is too slow or too heavy for the
  figure. Nothing was measured.

## Open questions

- The scripts in `figures/` only make the models, and rendering and
  posing are done in Rust or, where Rust cannot draw, by another front
  end. This is read as: if another engine draws, the pose still comes
  from the Rust core, which hands it bones and weights each frame. Is
  that the intent?
- On feelers, gills and a tail, a clip moves the same bones that a
  spring swings, and a reader such as three-vrm lets the spring win. Which
  owns those bones: the spring, with clips and drivers moving only the
  root bone of each chain, or the clip, with the spring switched off while
  it plays?
- Agree to the proposal in this file: way 3 for poses and clips, with
  the parts inside the `.vrm` and the face of each state in its clip;
  the moves to standards in the table (springs and gaze range from the
  `.vrm` only, body shapes as custom expressions) and the axes in the
  file's terms; our own renderer on wgpu, with Filament instead of Bevy
  as the fallback, and the `figure` crate the same either way.
- Does our own wgpu renderer draw a skinned, morphing figure inside the
  Compose app on the reference old tablet through OpenGL ES 3.0, survive
  the app's lifecycle, and stay under 8 ms a frame; and does Slint show
  it with a correct transparent edge on Linux? The two experiments above
  answer this.
