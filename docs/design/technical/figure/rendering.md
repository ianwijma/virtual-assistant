# Rendering

How the figure is drawn: wgpu on each platform, where the picture goes,
the passes, where an art style would go, see-through wings, frame rate
and power, and the budget. Part of [the figure framework](README.md).

Status: agreed by the owner. Nothing here is built yet. Details can still
change while it is built.

## Design

- **The shared Rust core draws the figure, through wgpu.**
  See [character control](../voice/character-control.md).
- **The first release draws the figures as they are built,** in their
  painted colours with ordinary soft shading. No art style is chosen. An
  art style, or a switch between looks such as a filter that makes the
  figure flat, is an option of the renderer on the same model and clips,
  and comes after the first release. See
  [assistant visuals](../../visual/assistant-visuals.md).
- **The voice page uses the same renderer, compiled to WebAssembly,** on
  WebGPU, or WebGL2 where a browser has no WebGPU. It comes after the
  first release. See [voice page](../clients/web-voice.md).

## The graphics backends

| Platform | First choice | Fallback | When |
|---|---|---|---|
| Linux desktop | Vulkan | OpenGL | First release |
| Android | Vulkan | OpenGL ES 3.0 | First release |
| Browser: voice page, admin panel | WebGPU | WebGL2 | After the first release |
| macOS, iOS | Metal | | After the first release |
| Windows | Direct3D 12 or Vulkan | OpenGL | After the first release |

- **One renderer within WebGL2's limits, everywhere.** It uses no compute
  shaders and no storage buffers, uniform buffers of at most 16 KB and
  textures of at most 2048 by 2048: wgpu's lowest set of limits. Then the
  OpenGL fallback and the browser are not a second renderer, and an old
  tablet without Vulkan draws the same picture.
- **Vulkan is tried first, OpenGL ES after.** About 7% of Android devices
  have no Vulkan, and some old ones have Vulkan drivers that misbehave. A
  short list of known bad graphics chips is sent straight to OpenGL ES,
  and a device setting can force it.
- **A device with neither,** such as one with only OpenGL ES 2, shows the
  still picture. wgpu needs OpenGL ES 3.0 at least.

**Skinning and shapes, within those limits:**

- **Bones on the graphics card.** The bone matrices go in one uniform
  buffer. 75 bones take under 5 KB of the 16 KB allowed.
- **Shapes on the processor.** WebGL2 has no storage buffers and only 16
  inputs per vertex, so 40 face shapes cannot go to the card as they
  are. Only the few shapes active at a moment are mixed, on the
  processor, into the face's vertices, and sent when the face changes.
  The face has a few thousand vertices, so this is small work. Mixing
  them on the card through a texture, as three.js does, is the way to go
  if it proves slow.

## Where the picture goes

- **The picture is only as large as the figure.** The core draws into a
  target the size of the figure's rectangle and a margin, with a camera
  shifted to match, so the picture is the same as a whole-screen one but
  much smaller. The client places it at the rectangle the core reports.
  This is how "only the character's part of the screen is drawn again",
  from [character control](../voice/character-control.md), is done.
- **The background is transparent,** with its colours premultiplied by
  their transparency, so the client lays it over its backdrop and under
  its glass.

| Client | Target | How it is shown |
|---|---|---|
| Desktop | A texture on Slint's own wgpu device | Slint shows a wgpu texture as an image, through its `unstable-wgpu-30` feature |
| Android | A surface from a view in the Compose screen | The view is placed at the figure's rectangle |
| Browser, later | A canvas | The canvas is placed at the figure's rectangle, under the page's HTML |

**Glass over the figure.** The whole screen is the character's room, so
the glass column or a sheet may lie over it. On Android, glass can blur
only what is drawn in the app's own views: a `TextureView` is, a
`SurfaceView` is drawn apart by the system and is not. A `TextureView`
costs a little more. Whether glass can blur the figure on each client,
and at what cost, is research still to do; see "Open questions".

## The passes

The first release draws the figures in their painted colours with
ordinary soft shading, and no art style is chosen. The passes are
described in general, as the places where a style, added later, goes. The
candidates on
[the style board](../../visual/examples/character-style-board.html) all
fit them: a material with light and shade, an outline, and a pass over
the finished picture.

| Pass | What it draws | Note |
|---|---|---|
| 1. Contact shadow | A soft dark patch on the floor under the figure | One flat shape. No real shadows |
| 2. Solid | The body and the face, in MToon's manner: a lit colour, a shade colour, a soft or hard edge between them, a rim of light | A style sets the edge, the rim and the light |
| 3. Outline | The mesh again, pushed out along its normals, back faces only, in the outline colour | MToon's own method. The width is set on the screen, so the line stays the same as the figure walks away, unless a style wants it otherwise |
| 4. See-through | Wings and other see-through parts, last | See below |
| 5. Screen pass | Whatever a style asks of the whole picture: lines found from depth and normals for a drawn look, a paper grain, a colour grade | Left out when there is no style, as in the first release |

- **One light,** from above and in front, and an even fill. It is fixed
  per view, not per figure. In dark mode the fill is lower and cooler, so
  the figure sits in the dark backdrop. When the tablet darkens with the
  room, the figure darkens with it.
- **Smooth edges by multisampling,** four samples, which WebGL2 and
  OpenGL ES 3.0 have. On a tablet of about five years old the figure is drawn at a lower
  resolution if it must be, three quarters of the screen's, and the
  outline keeps its width.
- **The flat, drawn look later** is this same set of passes: flat light, a
  strong outline, and the pose changed on every other frame, as in drawn
  animation. The last is a setting of the animation's step, not a pass.

## See-through wings

| Way | How | Gains | Costs |
|---|---|---|---|
| Cut-out | Each pixel of a wing is drawn whole or not at all | No sorting; outlines work; cheapest | Hard edges; nothing shows through the wing |
| See-through, sorted | The wings are blended, drawn last, as separate pieces sorted by distance each frame | Soft, glassy wings | Four pieces to sort; where two wings cross, a seam can show for a moment |
| See-through with depth | Blended, and writing depth, as MToon allows | No sorting | A wing hides the far part of itself |
| Alpha to coverage | Multisampling turns transparency into a fine pattern | No sorting; soft edges | Only with multisampling, and only a few steps of transparency |

**Recommended: cut-out for the outline of every wing, and see-through,
sorted, only where a style wants wings to be seen through,** such as a
bee's small, glassy wings. A butterfly's patterned wings are mostly solid
and need only the cut-out edge. Four pieces are cheap to sort.

## Frame rate and power

A household tablet is on all day. The figure must cost almost nothing
while nothing happens.

| Situation | Frames a second |
|---|---|
| Speaking, walking, a gesture or a reaction | 30 |
| Listening, thinking | 30 |
| Idle on a stage | 15, and none while it stands still between idle moves |
| The tablet's idle screen | 15 during an idle move, every 20 to 60 seconds; none in between |
| Asleep | 5, for a slow breath; none at the darkest step |
| Hidden: another app in front, the screen off, low-power mode, the figure fully covered | None. The core does not step the figure either |
| The device runs hot | The idle rates, whatever happens |

- **30 is the most, on every device,** also on a screen that refreshes 60
  or 120 times a second. It halves the work, and character animation at
  30 is normal; VRM Animation suggests 30 too. 60 on the desktop can be
  a setting later.
- **A frame is skipped when nothing moved.** When no bone or weight
  changed by more than a hair, and the springs have come to rest, the
  core asks for no frame until something changes.
- **Coming back from hidden,** the character carries on from where it
  is: clips resume, the springs are reset, and nothing is played to catch
  up.
- **After five minutes hidden,** the graphics resources are freed. They
  are made again from the kept package when the figure is shown.
- **Frame times are recorded,** so that the budget below rests on
  numbers from a tablet of about five years old.

## The budget

This replaces the starting budget in
[character control](../voice/character-control.md), with three changes:
a third material for see-through parts, more draw calls for their
outlines and the shadow, and a third texture for wing patterns.

| What | Budget | Why |
|---|---|---|
| Triangles | 10,000 | VRChat's "Good" for phones. A chibi needs fewer, and it is small on the screen |
| Bones | 75, springs included | VRChat's "Excellent". The three figures need 31 to 35 |
| Spring joints | 30 | The springs run 60 times a second |
| Meshes with a skin | 2: the body, and one more for see-through parts such as wings, as built | The bee and the butterfly draw see-through wings apart from the body |
| Materials | 3: body, face, see-through parts | The butterfly's wings need their own. A face of swapped pictures adds one for the eyes |
| Draw calls | 8, outlines and the shadow included | Three materials with outlines, the shadow, and a prop |
| Textures | 3 of at most 1024 by 1024 | Body, face, wings. About 5.5 MB each on the card, with their smaller copies |
| Shapes on the face | About 40 | VRM's 18 presets and the figure's own |
| Shapes active at once | 8 | Keeps the mixing on the processor small |
| Package on disk | 10 MB | |
| Memory for one figure | 40 MB, on the card and off it | |
| Time per frame on a tablet of about five years old | 8 ms of the 33 ms a frame has | Leaves room for the interface and the glass |

- **Textures are above VRChat's 10 MB for "Excellent".** Compressed
  texture formats for graphics cards would bring them to about a quarter.
  They need a step in the build and a reader, so they come after the
  first release.
- **Over the budget, a figure is drawn more cheaply,** as in
  [the figure framework](README.md): lower resolution, no outline, the
  idle frame rate. Far over it, it is the still picture.

## Verified and assumed

Verified on 29 November 2026:

- wgpu runs on Vulkan, Metal, Direct3D 12, OpenGL and WebGPU. OpenGL ES
  3.0 and WebGL2 are "best effort", a lower tier. On Linux and Android it
  uses Vulkan or OpenGL ES 3.0 and newer; on macOS and iOS, Metal. It is
  MIT or Apache 2.0, at version 30.0.2. From its repository and
  crates.io.
- wgpu's lowest limits, for OpenGL ES 3.0 and WebGL2: no storage buffers,
  no compute, uniform buffers of at most 16 KB, textures of at most 2048,
  16 inputs per vertex. From the source of `wgpu-types`.
- Slint can show a wgpu texture as an image, sharing Slint's own wgpu
  device and queue, through its `unstable-wgpu-29` or `unstable-wgpu-30`
  feature, which may change in a minor release. From Slint's
  documentation. Its wgpu renderers leave OpenGL out unless the app asks
  for it explicitly, so the desktop's OpenGL fallback must be requested.
  From Slint 1.19.1's source; see [standards](standards.md).
- MToon draws outlines with front faces culled, from the vertices after
  skinning, in widths set in the world or on the screen. Its
  see-through materials may write depth. From the MToon 1.0
  specification.
- VRM Animation suggests 30 frames a second. From its specification.
- VRChat's limits for phones: 10,000 triangles for "Good", 75 bones and
  10 MB of textures for "Excellent". From
  [character control](../voice/character-control.md).
- About 7% of Android devices have no Vulkan. From
  [assistant visuals](../../visual/assistant-visuals.md).

Assumed:

- That four-sample multisampling works through wgpu's OpenGL ES 3.0
  backend on a tablet of about five years old at an acceptable cost.
- That mixing face shapes on the processor is fast enough on a
  tablet of about five years old. Nothing was measured.
- That a `TextureView` on Android and a canvas in a browser can be blurred
  by the glass over them, and that Slint can blur an imported texture.
- That glass over a picture the size of the figure costs less than over
  one the size of the screen.
- That 8 ms a frame on a tablet of about five years old keeps it cool. The power a figure
  uses all day is an open question in
  [assistant visuals](../../visual/assistant-visuals.md), to be measured.

## Open questions

- Now that the oldest supported tablet is about five years old, do the
  limits chosen for a tablet of 2016 stay (within WebGL2 and OpenGL ES
  3.0, the budget as it is), or are they relaxed? Suggested answer: they
  stay for the first release; they cost little and also serve the
  browser.
- Can glass blur the figure on each client, and at what cost? On Android
  that needs a `TextureView` rather than a `SurfaceView`; on Linux, Slint
  blurring a texture from wgpu; in a browser, glass over a canvas. This
  is research still to do.
