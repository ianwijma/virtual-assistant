# The figure framework

The part of the shared Rust core that loads and animates an assistant's
character, and the small part of the shared web UI that draws it, on
every device. Part of
[the technical design](../README.md). How the character is controlled,
and the figure package and its manifest, are in
[character control](../voice/character-control.md). How it looks is in
[assistant visuals](../../visual/assistant-visuals.md).

Status: agreed by the owner. Nothing here is built yet. Details can still
change while it is built.

## Design

These are decided. They are repeated here only as the ground the
rest of this file stands on.

- **The character is a cute chibi figure in three dimensions,** with
  arms, legs and a face. See
  [assistant visuals](../../visual/assistant-visuals.md).
- **The framework is developed on three figures:** a bee, an axolotl and
  a butterfly with large wings. Each can be configured.
- **The AI model controls the character through reply tags,** and a
  figure declares which tags it has. See
  [character control](../voice/character-control.md).
- **The figure is a VRM 1.0 model made in Blender,** with extra bones for
  parts a person does not have.
- **three.js with `@pixiv/three-vrm` draws the figure** on a canvas in the
  web UI, on every client. The Rust core still decides the pose and the
  behaviour, so the character acts the same on every client. See
  [rendering](rendering.md).
- **The first release draws the figures as they are built,** in their
  painted colours with ordinary soft shading. No art style is chosen. An
  art style is a material and a pass over the picture, on the same model
  and clips, and can be added later.
- **Old tablets are not a concern for the first release.** No reference
  tablet is named and nothing is measured on one beforehand. A problem on
  a tablet is fixed when it shows up. The design stays as written: the
  budget, 30 frames a second and graphics within what a browser can do.
- **The first release moves the mouth by loudness** and places a tag by
  the voice's own timings, with an estimate from the text as the
  fallback.
- **There is never more than one character on a screen.** It is never
  drawn inside an A2UI screen, and while it is on the screen no card,
  row or notification draws it a second time; it reacts itself instead.
  Where the full figure is not on the screen, for example when a chat
  covers it, a small view framed on the face stands in: the head view,
  with its face animated and its mouth moving, as in the folded call.
  A card or a row shows an icon. See
  [character](../voice/character.md).
- **A touch on the character gives a small reaction,** such as a smile or
  a wave. It does not start listening or a conversation.
- **Movement is partly computed.** Besides a few authored clips, the
  character moves in answer to the content and the screen it is on: it
  walks to stay in view, turns to a card and looks at it, reacts to what
  is shown, and fits a phone, a tablet's stage, a desktop or a small head
  portrait.

## Documents

| Document | Covers |
|---|---|
| [figure-data.md](figure-data.md) | What a figure is made of at run time: bones, meshes, materials, expressions and options; how a package is loaded, kept and checked; how a figure is made |
| [figure-format.md](figure-format.md) | The file of a figure, for people and AI agents who make one: its model, its animations and the list of what it can do |
| [custom-figures.md](custom-figures.md) | How a household adds a figure of its own, the checks, where it is kept and who can use it |
| [animation.md](animation.md) | The layers of movement, authored clips and computed motion, and the small behaviour layer that turns the screen and the conversation into goals |
| [rendering.md](rendering.md) | Drawing with three.js and three-vrm in the web view of each client, where the picture goes, where a style would go, see-through wings, frame rate and power, the budget and the fallbacks |
| [standards.md](standards.md) | Which standards the figure's files follow and what is ours, how poses and clips are stored, and the checks of the exported files |

## Where the framework sits

The framework is one crate of the shared core, next to those in
[the repository layout](../repository.md), and one small module of the
shared web UI:

| Part | What it holds | Who uses it |
|---|---|---|
| `figure`, a Rust crate | Reading and checking a package, the manifest, the skeleton, clips, the layers, the behaviour layer. No graphics. It is also compiled to WebAssembly and runs in the page beside three.js | Every client that shows the character, the server (to check an imported figure and to make the prompt's lines from the manifest), and the check tool |
| The figure view, a TypeScript module in the component library | The canvas. It loads the `.vrm` with three.js and three-vrm and applies the pose it is given | Every client that shows the character, since every client is the same web UI |

The crate has no graphics code, so the server stays free of it, and the
logic that decides how the character moves can be tested without a
graphics card. The module decides nothing about behaviour: it draws the
pose.

**The pose crosses in the page, and three-vrm runs the springs.** The
`figure` crate is compiled to WebAssembly and runs in the page beside
three.js, as the core already builds for the browser (decision 709). Each
frame it hands the figure view the bones and the face's weights.
three-vrm runs the spring bones and applies look-at. Our earlier rule
still holds: springs own the feelers, gills and tails, and clips move only
the first bone of each such chain.

Everything the character does comes from three places, as in
[character control](../voice/character-control.md): the AI model's tags,
the voice and the system. The core already receives the first and the
last over the device's connection. The web UI adds only what the core
cannot know: where things are on its screen, when it can draw, and what
the person touches.

```text
   server                       the device
 ─────────                ──────────────────────────────────────────────

  state, events,   ───▶   shared core
  tag events,             ┌──────────────────────────────────────────┐
  speech audio            │ figure                                   │
                          │   package ─▶ rig (bones, shapes, parts)  │
  web UI           ───▶   │   behaviour: context ─▶ goals            │
  layout, visibility,     │   layers: goals, clips, tags ─▶ pose     │
  frame clock, touch,     │   mouth: played audio ─▶ loudness        │
  audio position          └──────────────────────────────────────────┘
                                             │ pose each frame
                                             ▼
                          web UI: the figure view
                          ┌──────────────────────────────────────────┐
                          │ three.js and three-vrm on a canvas       │
                          │   .vrm + pose ─▶ picture                 │
                          └──────────────────────────────────────────┘
```

## What each client gives and gets

Every client is the same web UI in a web view or a browser, so the
figure view gets the same things everywhere.

**The web UI supplies:**

| What | Why | Where it comes from |
|---|---|---|
| A place to draw | The picture has to go somewhere | A canvas in the page, placed at the figure's rectangle, under the glass and the page's HTML |
| A frame clock | Frames follow the screen's refresh and stop when not wanted | The browser's animation frame |
| The layout | The character must know where the cards, the column and the controls are | Rectangles from the DOM |
| Visibility | Nothing is drawn when nobody can see it | The page visible or hidden; on Android also the screen off and low-power mode, from the app |
| Touch and pointer | A touch on the figure, for a small reaction | Pointer events on the canvas |
| The audio position | The mouth must follow the sound that is heard now, not the sound that was sent | How far playback has got, and the output's delay, from the device's audio |
| Settings | Reduced motion, light or dark, a slower frame rate | From the device's settings and ours |

**The core gives back:**

- **The pose,** each frame: the bones and the face's weights, which the
  figure view applies and draws.
- **The figure's rectangle** on the screen, each frame it moves, so that
  the web UI can place the canvas there and knows where a touch lands.
- **When the next frame is wanted:** now, at a later time, or not until
  something changes. This is how the frame rate drops when the character
  is still.
- **A status:** live, a still picture, or failed with a reason. See
  "When something fails" below.

**The interface, in outline.** These are shapes, not code.

```rust
// One per place the character is shown on a screen.
struct FigureView {
    view: ViewKind,
    scale: f32,                  // device pixels per logical pixel
    reduced_motion: bool,
    scheme: Scheme,              // light or dark
}

enum ViewKind {
    Stage,     // the whole figure, with room to walk: the tablet, the phone's call
    Standing,  // the whole figure, no room to walk: the desktop launcher
    Head,      // a live view framed on the face, only where the full figure is not on the screen
    Portrait,  // a still view framed on the face, made once, where a still picture is wanted
}

// From the client, whenever it changes.
struct Layout {
    size: Size,                  // the view, in logical pixels
    safe: Insets,                // what the system bars cover
    floor: Option<f32>,          // where the figure stands, such as the tablet's shelf
    regions: Vec<Region>,        // what is on the screen
    focus: Option<RegionId>,     // what was just shown, if anything
}

struct Region {
    id: RegionId,                // the A2UI component's id, or a fixed name
    kind: RegionKind,            // card, column, sheet, controls, notification, clock
    rect: Rect,
}

// Back to the web UI, after each step.
struct FrameResult {
    pose: Pose,                  // bones and the face's weights
    figure_rect: Rect,
    next: NextFrame,             // Now, At(time), or OnChange
    status: Status,              // Live, Still, Failed(reason)
}
```

- **A region's id is the A2UI component's id** where there is one, so the
  core knows that the card it was told about is the rectangle it is now
  given. Fixed parts of a screen have fixed names, such as `column`,
  `controls` and `sheet`.
- **One character per screen.** A screen that shows the figure on a
  stage does not also draw a live head, and no card or row on it draws
  the character. The A2UI catalog has no Character component, so a screen the
  assistant composed never holds a figure; see [A2UI](../a2ui.md).
- **The admin panel draws one moving figure at a time,** in the same way:
  beside an assistant's settings, on the Figures page and in the review of a
  new figure. Its small tiles are the still pictures in the package, one for
  each choice of an option.

## When something fails

The character never blocks a conversation. Whatever fails, the person can
still talk, and the controls on the screen still show the state.

| What fails | What is shown | What else happens |
|---|---|---|
| The figure's package is not on the device yet, or its hash does not match | The version kept before | It is fetched again in the background |
| The figure is not on the device at all | The figure's still picture, if it is kept; otherwise the plain form, a ring that moves with the sound | Logged |
| The figure is over the budget for this device | It is drawn more cheaply: lower resolution, no outline, a lower frame rate. Far over it, the still picture | A warning on the figure's page in the admin panel |
| WebGL 2 cannot start in the web view | The still picture alone, in the chosen look (decision 2728) | The device reports its "Character" capability as a still view, so the model is offered fewer tags. It tries again the next time the view is opened |
| WebGL falls back to drawing in software, as can happen in WebKitGTK on Linux | The same figure, drawn more cheaply as in the row on the budget above, and then the still picture | The measured frame time decides; there is no setting for it |
| The WebGL context is lost, such as when Android takes the graphics back in the background | The still picture | The figure is loaded again from the kept package when the context comes back, at most once in ten seconds, or when the view is shown again |

- **The app ships no figures.** A figure is fetched once from the server
  by its hash and kept, and a newer version is fetched by its hash, as in
  [character control](../voice/character-control.md). Until then, on a
  first start or on a device that cannot reach home, the still picture or
  the plain ring shows.
- **The capability follows what the device can really show.** The
  "Character" capability in [the protocol](../server/protocol.md) already
  carries the view; drawing that fails lowers it, so that the model is
  not offered tags the device cannot show.

## Accessibility

- **Reduced motion,** from the device's setting or ours, replaces walking
  with a fade out where the character stands and in at its new place,
  each at most 100 ms, as in
  [assistant visuals](../../visual/assistant-visuals.md).
  The face still changes, blinks and speaks. Gestures, wing beats and
  swinging parts move slower and smaller, and idle wandering stops.
- **The springs are reset at a fade,** so that a figure that appears in
  a new place does not swing as if it had been thrown there.
- **Nothing is said by the figure alone.** Every state the character
  shows is also shown by the screen: a muted microphone by the pressed
  button, a voice that is not recognised by the Guest chip, a
  conversation that is about to close by the column. A tag never carries
  information that the words do not. This follows
  [the visual design](../../visual/README.md).
- **For a screen reader the figure is one element** with a name and a
  state, such as "Bee, listening". The client gives it that name from the
  state the core reports. Tags are not read out.
- **No flashing.** No reaction flashes more than three times a second,
  such as a light bulb that blinks. Wing beats are movement, not flashes
  of light, and keep their brightness steady.

## Testing, kept small

The aim is a working character first, as
[the repository's rules](../repository.md) ask. These few tests are the
ones a change needs to be trusted:

| Test | What it checks | How |
|---|---|---|
| Manifest | A good manifest reads; a bad one gives a clear error; an unknown field is ignored | A handful of small manifests in the `figure` crate |
| Figure check | Each of the three figures passes the check tool | The check tool runs in CI over the packages in the repository. See [figure data](figure-data.md) |
| Layers | The rules of [animation](animation.md) hold: a gesture is dropped while walking but its expression plays, a change of state wins over a tag, blinking pauses during a wink | A script of timed inputs is fed to the layers with a fixed step and a fixed seed; the goals and a few bone angles are compared, within a small tolerance |
| Behaviour | A card that appears where the character stands leaves it standing still; a sheet that covers it makes it walk to a free place; a ringing timer makes it point at the timer's card | The same kind of script, with a made-up layout |

Not in the first release:

- **Golden frames,** pictures compared pixel by pixel in CI. Graphics in
  CI is fragile, and a software renderer on Linux can come later.
- **A contact sheet** instead: a tool that draws every tag, state and
  option of a figure into one picture, run by hand. It is how the owner
  reviews a figure, and how an agent shows that a change looks right.

The figure view's demo page plays its own `speech.ogg` (9 KB, made with
ffmpeg, free to ship), kept in `packages/figure-view/demo`.

## The pose

One frame of the pose holds:

- a rotation for each bone: a humanoid bone by its VRM name, and a driven
  extra bone by its node name. A humanoid name always wins, and the check
  tool refuses a figure that drives a node with a humanoid name. The
  protocol crate's comment on `BonePose.bone` is brought in step in a
  small pull request of its own;
- the position of the hips;
- a weight from 0 to 1 for each expression;
- where the eyes look, when they look at something.

The type lives in the protocol crate, so that the TypeScript type is
generated with the others. Each frame the view calls
`step(frame time, audio position)` on the core in WebAssembly, and the core
returns the `Pose` of the protocol crate as JSON text, which the view
parses. A faster form, such as numbers in a shared buffer, comes only if
this shows up as slow on a tablet.

On the desktop and on Android the speech is played by the device's core, not by
the page. The page gets each `voice.played` over the bridge and steps its audio
position from the last report on its own clock, at most 150 ms ahead of it. The
position is cleared when playback stops or the reply ends. How loud the speech
is comes with it, for the mouth: see [animation](animation.md).

## The order of the build

Each step ends in something that can be seen.

1. **A figure on the screen.** In Tauri 2 on the owner's Linux machine
   (see [the desktop client](../clients/desktop.md)), a
   page loads a rough axolotl from the kit, exported through the VRM
   Add-on, and draws it with three-vrm, lit plainly, in its rest pose. It plays one idle
   clip, blinks, and opens its mouth with the loudness of a sound file. A
   key switches between idle, listening and thinking. This is the
   smallest slice that shows a figure reacting.
2. **Driven by the server.** The page joins the server as a device and
   follows the real state, tag events and speech audio. Expressions from
   tags, gestures with channels, and look-at.
3. **On the tablet.** The Android app shows the stage. The layout comes
   from the page; the character walks to stay in view, turns to a card,
   and points at a ringing timer. The frame-rate policy is measured on a
   tablet of about five years old here.
4. **In the launcher and the phone's call.** The standing view in the
   launcher, the whole figure on the phone, and the live head in the
   folded call.
5. **All three figures, in full.** The bee and the butterfly bring
   hovering and flying as tags, wing beats, see-through wings and
   patterns; the options; the still pictures; the check tool in CI.
6. **Failure and power.** The ladder of fallbacks, the budget checks at
   load, and the slower frame rates.
7. **An art style, later and optional.** A material, an outline and a
   pass over the picture replace the plain light. It needs no change to a
   figure.

The axolotl comes first because it walks and has no see-through parts:
its gills and tail test the springs, and nothing else is new. The bee
then adds flight, and the butterfly adds large see-through wings.

## Prior art

| Project | What it does | Take | Avoid |
|---|---|---|---|
| [three-vrm](https://github.com/pixiv/three-vrm) (MIT) | VRM in the browser, in packages for the core, MToon, spring bones, node constraints and VRM Animation | What draws our figures, with three.js. The order of an update: the humanoid, look-at, expressions, node constraints, spring bones, then materials. Its "normalised" humanoid, through which a clip is applied to any model's bones whatever their own axes | |
| [UniVRM](https://github.com/vrm-c/UniVRM) (MIT) | The reference implementation of VRM, in Unity | A second reading of the specification where it is vague | Unity |
| [vrm-spec](https://crates.io/crates/vrm-spec) (pixiv, Apache 2.0) | Rust types for the VRM data | Candidate for reading VRM's extensions, instead of writing the types ourselves | |
| [bevy_vrm](https://github.com/unavi-xyz/bevy_vrm), [bevy_vrm1](https://github.com/not-elm/bevy_vrm1) (MIT or Apache 2.0) | VRM in the Bevy engine; bevy_vrm1 also plays VRM Animation and has spring bones, look-at and node constraints | A reference for VRM in Rust | A whole game engine |
| [vrm-runtime](https://github.com/nanowater/vrm-runtime-rs) (MIT or Apache 2.0) | A VRM 1.0 loader, check, animation and spring bones for Rust, without a renderer | Worth watching | Depending on it: two commits and one release, from August 2026 |
| [Bevy's animation graph](https://docs.rs/bevy/latest/bevy/animation/graph/struct.AnimationGraph.html) | Clips blended in a graph of blend and add nodes, with masks of bones | Masks as groups of bones, and adding a clip on top of another | A general graph: a fixed stack of layers is enough |
| [Godot's AnimationTree](https://docs.godotengine.org/en/stable/tutorials/animation/animation_tree.html) | State machines, blends and one-shot nodes | The one-shot with its own fade in, fade out and a filter of bones: our gesture | |
| [Inochi2D](https://github.com/Inochi2D/inochi2d) (BSD 2-Clause), Live2D | Puppets of drawn layers, deformed by named parameters | Contrast only. Their named parameters are like our part drivers | Drawn layers: the character is in three dimensions |
| VRChat's performance ranks | Limits for avatars on phones | The starting numbers of the budget | |

## Verified and assumed

Verified on 29 November 2026, from each project's own pages, source and
crates.io:

- three-vrm updates in this order: the humanoid, look-at, expressions,
  node constraints, spring bones, then materials. From `VRMCore.ts` and
  `VRM.ts` in its repository. It maps clips onto a "normalised" rig of
  the humanoid bones. Its repository has packages for the core, MToon,
  spring bones, node constraints and VRM Animation. Its latest release
  is 3.6.0, of 24 November 2026. It is MIT.
- UniVRM is MIT. Inochi2D is BSD 2-Clause.
- On crates.io: glam 0.34.3, bevy 0.20.1, bevy_vrm 0.5.0, bevy_vrm1
  0.11.1 and vrm-runtime 0.1.0 are MIT or Apache 2.0; vrm-spec 0.1.1, from pixiv, is Apache 2.0; gltf 1.4.1 is MIT
  or Apache 2.0, and its last release is of May 2024, with commits until
  May 2026.
- bevy_vrm1 targets Bevy 0.20, supports only VRM 1.0, and says it is at
  an early stage. vrm-runtime has two commits and does not draw.
- Bevy's animation graph has clip, blend and add nodes, and masks made of
  groups of bones. Godot's one-shot node has its own fade in and fade
  out, and filters of tracks.

Assumed:

- That one live figure per screen is enough for every screen designed so
  far.
- That a client can tell the core where playback has got, with the
  output's delay, closely enough for the mouth. No playback design exists
  yet in [the voice design](../voice/README.md).
- That a layout of rectangles is enough to place the character, and that
  the web UI can report them cheaply from the DOM as they change.
- That the three first figures, with their still pictures, add about 30
  MB to the app.

## Open questions

None at the moment.
