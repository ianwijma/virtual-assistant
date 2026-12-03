# Rendering

How the figure is drawn: three.js and three-vrm in the web view of each
client, where the picture goes, where an art style would go, see-through
wings, frame rate and power, the budget and the fallbacks. Part of
[the figure framework](README.md).

Status: agreed by the owner. Nothing here is built yet. Details can still
change while it is built.

## Design

- **three.js with `@pixiv/three-vrm` draws the figure,** on a canvas in
  the shared web UI, on every client. The Rust core decides the pose and
  hands it over; the figure view applies it and draws. See
  [the figure framework](README.md).
- **The first release draws the figures as they are built,** in their
  painted colours with ordinary soft shading. No art style is chosen. An
  art style, or a switch between looks such as a filter that makes the
  figure flat, is a material and a pass over the picture, on the same
  model and clips, and comes after the first release. See
  [assistant visuals](../../visual/assistant-visuals.md).
- **The same figure is drawn on every machine.** There is no simpler
  figure and no setting for one. A machine whose WebGL is too slow is
  met by the ladder under [When it cannot be drawn](#when-it-cannot-be-drawn).

## Where it is drawn

| Client | Web engine | When |
|---|---|---|
| Linux desktop, in Tauri 2 | WebKitGTK | First release |
| Android phone and tablet, in Tauri 2 | The Android system web view | First release |
| Admin panel and voice page | The person's browser | The admin panel shows still pictures in the first release; the voice page comes after it |
| macOS, Windows, iOS | Each system's web view | After the first release |

- **WebGL 2 everywhere.** three.js draws through WebGL 2 in every engine
  above. WebGPU is not used, since WebKitGTK has none. See
  [a JavaScript front end](../../../reference/javascript-front-end.md).
- **WebGL can fall back to drawing in software without an error,** in
  WebKitGTK, and the page cannot read which graphics card it has. So the
  page cannot tell that it is slow from the graphics card. It reads the
  frame time it measures, and the ladder below applies. See [Tauri 2 as the shell](../../../reference/tauri.md).
- **Bones and face shapes are three.js's own.** It skins the mesh on the
  graphics card and mixes the face's morph targets there too. The pose
  comes from the `figure` crate, compiled to WebAssembly and run in the
  page, as bones and face weights each frame. three-vrm runs the spring
  bones and applies look-at on top of it.

## Where the picture goes

- **The canvas is only as large as the figure.** The web UI places it at
  the figure's rectangle and a margin, which the core reports, with a
  camera shifted to match, so the picture is the same as a whole-screen
  one but much smaller. This is how "only the character's part of the
  screen is drawn again", from
  [character control](../voice/character-control.md), is done.
- **The background is transparent,** so the canvas lies over our
  backdrop and under the glass and the page's HTML.

**Glass over the figure.** The whole screen is the character's room, so
the glass column or a sheet may lie over it. In the web UI that is CSS
glass over the figure's canvas. It blurs the figure's canvas, like
anything else behind it. The glass trial (`apps/glass-trial`) has a test
page where this is seen, and on the owner's Linux machine it works in
WebKitGTK. In the Linux desktop client the glass is drawn by one canvas
instead, which draws the figure too. See
[the desktop client](../clients/desktop.md#glass-over-the-desktop).

## The look, and where a style would go

The first release draws the figures in their painted colours with
ordinary soft shading, and no art style is chosen. The steps are
described in general, as the places where a style, added later, goes. The
candidates on
[the style board](../../visual/examples/character-style-board.html) all
fit them: a material with light and shade, an outline, and a pass over
the finished picture.

| Step | What it draws | Note |
|---|---|---|
| 1. Contact shadow | A soft dark patch on the floor under the figure | One flat shape. No real shadows |
| 2. Solid | The body and the face. As built, plain glTF materials with soft shading; a style could use MToon, which three-vrm draws: a lit colour, a shade colour, an edge between them, a rim of light | A style sets the edge, the rim and the light |
| 3. Outline | MToon's outline: the mesh again, pushed out along its normals, back faces only | Left out when there is no style, as in the first release |
| 4. See-through | Wings and other see-through parts, last | See below |
| 5. Pass over the picture | Whatever a style asks of the whole picture: lines found from depth and normals for a drawn look, a paper grain, a colour grade | Left out when there is no style |

- **One light,** from above and in front, and an even fill. It is fixed
  per view, not per figure. In dark mode the fill is lower and cooler, so
  the figure sits in the dark backdrop. When the tablet darkens with the
  room, the figure darkens with it. The figure is also dimmed while the
  muted flag is set, as if the lights went off; its colours do not change
  otherwise.
- **Smooth edges by WebGL's multisampling.** On a tablet of about five
  years old the figure is drawn at a lower resolution if it must be,
  three quarters of the screen's.
- **The flat, drawn look later** is this same set of steps: flat light, a
  strong outline, and the pose changed on every other frame, as in drawn
  animation. The last is a setting of the animation's step, not a step
  of the drawing.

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
and need only the cut-out edge, as built. Four pieces are cheap to sort.

## Frame rate and power

A household tablet is on all day. The figure must cost almost nothing
while nothing happens. The power it uses is not measured or designed for
now; the frame rates below stay as written, and a problem is fixed when
it shows up.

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
  or 120 times a second. The figure view draws on every second animation
  frame or fewer. It halves the work, and character animation at 30 is
  normal; VRM Animation suggests 30 too. 60 on the desktop can be a
  setting later.
- **A frame is skipped when nothing moved.** When no bone or weight
  changed by more than a hair, and the springs have come to rest, no
  frame is drawn until something changes.
- **Coming back from hidden,** the character carries on from where it
  is: clips resume, the springs are reset, and nothing is played to catch
  up.
- **After five minutes hidden,** the figure's graphics resources are
  freed. They are made again from the kept package when the figure is
  shown.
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
| Shapes active at once | 8 | Keeps the face's work small |
| Package on disk | 10 MB | |
| Memory for one figure | 40 MB, on the card and off it | |
| Time per frame on a tablet of about five years old | 8 ms of the 33 ms a frame has | Leaves room for the interface and the glass |

- **Textures are above VRChat's 10 MB for "Excellent".** Compressed
  texture formats for graphics cards would bring them to about a quarter.
  They need a step in the build, so they come after the first release.
- **Over the budget, a figure is drawn more cheaply,** as in
  [the figure framework](README.md): lower resolution, no outline, the
  idle frame rate. Far over it, it is the still picture.

## When it cannot be drawn

The ladder, from the best to the plainest, as in
[the figure framework](README.md#when-something-fails):

1. The live figure.
2. The same figure drawn more cheaply, when it is over the budget.
3. The figure's still picture.
4. The plain form: a ring that moves with the sound.

## Verified and assumed

Verified on 29 November 2026:

- `@pixiv/three-vrm` 3.6 is under the MIT licence and mature. From
  [a JavaScript front end](../../../reference/javascript-front-end.md),
  from documentation, and from three-vrm's repository; see
  [the figure framework](README.md#verified-and-assumed).
- three.js r187 with three-vrm 3.6.0 loads our three figures and plays
  every clip, under Node without WebGL. From the checks in
  [standards](standards.md).
- In WebKitGTK, WebGL can fall back to slow software drawing with no
  error, and there is no WebGPU. From
  [a JavaScript front end](../../../reference/javascript-front-end.md)
  and [Tauri 2 as the shell](../../../reference/tauri.md).
- MToon draws outlines with front faces culled, from the vertices after
  skinning, in widths set in the world or on the screen. Its
  see-through materials may write depth. From the MToon 1.0
  specification.
- VRM Animation suggests 30 frames a second. From its specification.
- VRChat's limits for phones: 10,000 triangles for "Good", 75 bones and
  10 MB of textures for "Excellent". From
  [character control](../voice/character-control.md).

Assumed:

- That three.js is under the MIT licence, as three-vrm is. It is checked
  when it is added.
- That WebGL's multisampling works in the Android web view on a tablet of
  about five years old at an acceptable cost.
- That CSS glass over the figure's canvas blurs it in Chromium and
  Safari. In WebKitGTK it is verified on the owner's machine.
- That glass over a canvas the size of the figure costs less than over
  one the size of the screen.
- That 8 ms a frame on a tablet of about five years old keeps it cool.
  The power a figure uses all day is not measured or designed for now.
  A problem is fixed when it shows up.

## Open questions

- Which camera and light numbers does the figure view use? The design
  names one key light from above and in front with an even fill, but no
  numbers.
  Suggested answer: those of the glass trial: a camera with a 28 degree
  field of view framing the whole figure, a hemisphere light of 2.4 as
  the fill and a key light of 1.7, with the dark-mode values of the
  trial.
