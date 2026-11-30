# The figure framework

The part of the shared Rust core that loads, animates and draws an
assistant's character on every device. Part of
[the technical design](../README.md). How the character is controlled,
and the figure package and its manifest, are in
[character control](../voice/character-control.md). How it looks is in
[assistant visuals](../../visual/assistant-visuals.md).

Status: draft. Every section headed "Proposal" is written for the owner
to review and is not decided. Nothing here is built yet.

## Design

These are decided, or stand as answers under "To confirm" in
[the open questions](../../../open-questions.md). They are repeated here
only as the ground the proposals stand on.

- **The character is a cute chibi figure in three dimensions,** with
  arms, legs and a face. See
  [assistant visuals](../../visual/assistant-visuals.md).
- **The framework is developed on three figures:** a bee, an axolotl and
  a butterfly with large wings. Each can be configured.
- **The AI model controls the character through reply tags,** and a
  figure declares which tags it has. See
  [character control](../voice/character-control.md).
- **The figure is a VRM 1.0 model made in Blender,** with extra bones for
  parts a person does not have, drawn by our own renderer in the shared
  Rust core, through wgpu. (To confirm.)
- **The first release draws the figures as they are built,** in their
  painted colours with ordinary soft shading. No art style is chosen. An
  art style is an option of the renderer, on the same model and clips,
  and can be added later.
- **The first release moves the mouth by loudness** and estimates a tag's
  time from the text. (To confirm.)
- **There is never more than one character on a screen.** It is never
  drawn inside an A2UI screen, and while it is on the screen no card,
  row or notification draws it a second time; it reacts itself instead.
  Where the full figure is not on the screen, for example when a chat
  covers it, a small view framed on the face stands in: the head view,
  with its face animated and its mouth moving. See
  [character](../voice/character.md).
- **Movement is partly computed.** Besides a few authored clips, the
  character moves in answer to the content and the screen it is on: it
  walks to stay in view, turns to a card and looks at it, reacts to what
  is shown, and fits a phone, a tablet's stage, a desktop or a small head
  portrait.

## Documents

| Document | Covers |
|---|---|
| [figure-data.md](figure-data.md) | What a figure is made of at run time: bones, meshes, materials, expressions and options; how a package is loaded, kept and checked; how a figure is made |
| [animation.md](animation.md) | The layers of movement, authored clips and computed motion, and the small behaviour layer that turns the screen and the conversation into goals |
| [rendering.md](rendering.md) | Drawing with wgpu on each platform, the passes, where a style would go, frame rate and power, and the budget |
| [standards.md](standards.md) | Which standards the figure's files follow and what is ours, how poses and clips are stored, the checks of the exported files, whether Rust can draw in every client, and the fallback |

## Proposal: where the framework sits

The framework is two crates of the shared core, next to those in
[the repository layout](../repository.md):

| Crate | What it holds | Who uses it |
|---|---|---|
| `figure` | Reading and checking a package, the manifest, the skeleton, clips, the layers, the behaviour layer. No graphics | Every client that shows the character, the server (to check an imported figure and to make the prompt's lines from the manifest), and the check tool |
| `figure-render` | Skinning, the materials, the passes and the frame policy, on wgpu | Every client that shows the character |

The split keeps the server free of graphics code, and keeps the logic
that decides how the character moves testable without a graphics card.
[Character control](../voice/character-control.md) asks for "a crate of
its own"; this proposes two.

Everything the character does comes from three places, as in
[character control](../voice/character-control.md): the AI model's tags,
the voice and the system. The core already receives the first and the
last over the device's connection. The client adds only what the core
cannot know: where things are on its screen, when it can draw, and what
the person touches.

```text
   server                       the device
 ─────────                ──────────────────────────────────────────────

  state, events,   ───▶   shared core
  tag events,             ┌──────────────────────────────────────────┐
  speech audio            │ figure                                   │
                          │   package ─▶ rig (bones, shapes, parts)  │
  client           ───▶   │   behaviour: context ─▶ goals            │
  layout, visibility,     │   layers: goals, clips, tags ─▶ pose     │
  frame clock, touch,     │   mouth: played audio ─▶ loudness        │
  audio position          ├──────────────────────────────────────────┤
                          │ figure-render (wgpu)                     │
                          │   pose ─▶ picture                        │
                          └──────────────────────────────────────────┘
  client           ◀───   the picture, where it goes on the screen,
                          when the next frame is wanted, and a status
```

## Proposal: what each client gives and gets

**Each client supplies:**

| What | Why | Desktop (Slint) | Android, phone and tablet | Voice page, later |
|---|---|---|---|---|
| A place to draw | The picture has to go somewhere | A wgpu texture on Slint's own wgpu device, shown as an image | A surface from a view in the Compose screen | A canvas under the page's HTML |
| A frame clock | Frames follow the screen's refresh and stop when not wanted | Slint's rendering callback | Android's Choreographer | The browser's animation frame |
| The layout | The character must know where the cards, the column and the controls are | Rectangles from Slint's layout | Rectangles from Compose | Rectangles from the page |
| Visibility | Nothing is drawn when nobody can see it | Window shown, hidden or covered | App in front, screen off, low-power mode | Page visible or hidden |
| Touch and pointer | A touch on the figure, later | Pointer events on the image | Touch events on the view | Pointer events on the canvas |
| The audio position | The mouth must follow the sound that is heard now, not the sound that was sent | How far playback has got, and the output's delay | The same, from Android's audio output | The same, from the browser |
| Settings | Reduced motion, light or dark, a slower frame rate | From the device's settings | The same | The same |

**The core gives back:**

- **The picture,** drawn into the place the client gave.
- **The figure's rectangle** on the screen, each frame it moves, so that
  the client can place the picture there and knows where a touch lands.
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
    target: DrawTarget,          // a window surface, or a texture on a shared device
    scale: f32,                  // device pixels per logical pixel
    reduced_motion: bool,
    scheme: Scheme,              // light or dark
}

enum ViewKind {
    Stage,     // the whole figure, with room to walk: the tablet, the phone's call
    Standing,  // the whole figure, no room to walk: the desktop launcher
    Head,      // a live view framed on the face, only where the full figure is not on the screen
    Portrait,  // a still view framed on the face, made once: a list row on a screen with no character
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

// Back to the client, after each frame.
struct FrameResult {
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
  the character. A list row on a screen with no character uses a still
  portrait. The A2UI catalog has no Character component, so a screen the
  assistant composed never holds a figure; see [A2UI](../a2ui.md).
  (To confirm.)
- **The admin panel shows still pictures** in the first release, made
  when the package is built, one for each choice of an option. A live
  view in the admin panel comes with the renderer in WebAssembly, after
  the first release.

## Proposal: when something fails

The character never blocks a conversation. Whatever fails, the person can
still talk, and the controls on the screen still show the state.

| What fails | What is shown | What else happens |
|---|---|---|
| The figure's package is not on the device yet, or its hash does not match | The copy of the same figure that comes with the app, or the version kept before | It is fetched again in the background |
| The figure is not on the device at all | The figure's still picture, if it is kept; otherwise the plain form, a ring that moves with the sound | Logged |
| The figure is over the budget for this device | It is drawn more cheaply: lower resolution, no outline, a lower frame rate. Far over it, the still picture | A warning on the figure's page in the admin panel |
| The renderer cannot start: no graphics adapter, or the driver fails | The still picture, with the mouth's movement shown by the ring | The device reports its "Character" capability as a still view, so the model is offered fewer tags. It tries again the next time the view is opened |
| The graphics device is lost, such as when Android takes it back in the background | Nothing, until the view is shown again | The renderer is made again from the kept package |

- **The three first figures come with the app,** in every client's
  build. A first start, or a device that cannot reach home, has them at
  once. A newer version on the server is fetched by its hash, as in
  [character control](../voice/character-control.md).
- **The capability follows what the device can really show.** The
  "Character" capability in [the protocol](../server/protocol.md) already
  carries the view; a renderer that fails lowers it, so that the model is
  not offered tags the device cannot show.

## Proposal: accessibility

- **Reduced motion,** from the device's setting or ours, replaces walking
  with a fade out where the character stands and in at its new place,
  each at most 100 ms, as in
  [assistant visuals](../../visual/assistant-visuals.md). (To confirm.)
  The face still changes, blinks and speaks. Gestures, wing beats and
  swinging parts move slower and smaller, and idle wandering stops.
  (To confirm.)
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

## Proposal: testing, kept small

The aim is a working character first, as
[the repository's rules](../repository.md) ask. These few tests are the
ones a change needs to be trusted:

| Test | What it checks | How |
|---|---|---|
| Manifest | A good manifest reads; a bad one gives a clear error; an unknown field is ignored | A handful of small manifests in the `figure` crate |
| Figure check | Each of the three figures passes the check tool | The check tool runs in CI over the packages in the repository. See [figure data](figure-data.md) |
| Layers | The rules of [animation](animation.md) hold: a gesture is dropped while walking but its expression plays, a change of state wins over a tag, blinking pauses during a wink | A script of timed inputs is fed to the layers with a fixed step and a fixed seed; the goals and a few bone angles are compared, within a small tolerance |
| Behaviour | A card that appears where the character stands makes it walk to a free place; a ringing timer makes it point at the timer's card | The same kind of script, with a made-up layout |

Not in the first release:

- **Golden frames,** pictures compared pixel by pixel in CI. Graphics in
  CI is fragile, and a software renderer on Linux can come later.
- **A contact sheet** instead: a tool that draws every tag, state and
  option of a figure into one picture, run by hand. It is how the owner
  reviews a figure, and how an agent shows that a change looks right.

## Proposal: the order of the build

Each step ends in something that can be seen.

1. **A figure on the screen.** A small viewer program on the Linux
   desktop loads a rough axolotl from the kit, exported through the VRM
   Add-on, and draws it lit plainly in its rest pose. It plays one idle
   clip, blinks, and opens its mouth with the loudness of a sound file. A
   key switches between idle, listening and thinking. This is the
   smallest slice that shows a figure reacting.
2. **Driven by the server.** The viewer joins the server as a device and
   follows the real state, tag events and speech audio. Expressions from
   tags, gestures with channels, and look-at.
3. **On the tablet.** The Android app shows the stage. The layout comes
   from Compose; the character walks to stay in view, turns to a card,
   and points at a ringing timer. The frame-rate policy is measured on an
   old tablet here.
4. **In the launcher and the phone's call.** The standing view in Slint,
   the whole figure on the phone, and the live head in the folded call.
5. **All three figures, in full.** The bee and the butterfly bring
   hovering and flying as tags, wing beats, see-through wings and
   patterns; the options; the still pictures; the check tool in CI.
6. **Failure and power.** The ladder of fallbacks, the budget checks at
   load, and the slower frame rates.
7. **An art style, later and optional.** An option of the renderer: its
   material, outline and screen pass replace the plain light. It needs
   no change to a figure.

The axolotl comes first because it walks and has no see-through parts:
its gills and tail test the springs, and nothing else is new. The bee
then adds flight, and the butterfly adds large see-through wings.

## Prior art

| Project | What it does | Take | Avoid |
|---|---|---|---|
| [three-vrm](https://github.com/pixiv/three-vrm) (MIT) | VRM in the browser, in packages for the core, MToon, spring bones, node constraints and VRM Animation | The order of an update: the humanoid, look-at, expressions, node constraints, spring bones, then materials. Its "normalised" humanoid, through which a clip is applied to any model's bones whatever their own axes | |
| [UniVRM](https://github.com/vrm-c/UniVRM) (MIT) | The reference implementation of VRM, in Unity | A second reading of the specification where it is vague | Unity |
| [vrm-spec](https://crates.io/crates/vrm-spec) (pixiv, Apache 2.0) | Rust types for the VRM data | Candidate for reading VRM's extensions, instead of writing the types ourselves | |
| [bevy_vrm](https://github.com/unavi-xyz/bevy_vrm), [bevy_vrm1](https://github.com/not-elm/bevy_vrm1) (MIT or Apache 2.0) | VRM in the Bevy engine; bevy_vrm1 also plays VRM Animation and has spring bones, look-at and node constraints | A reference for VRM in Rust. It draws through the same wgpu, so [standards](standards.md) proposes Filament as the fallback instead | A whole game engine in every client |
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
- On crates.io: wgpu 30.0.2 (12 November 2026), glam 0.34.3, bevy 0.20.1,
  bevy_vrm 0.5.0, bevy_vrm1 0.11.1 and vrm-runtime 0.1.0 are MIT or
  Apache 2.0; vrm-spec 0.1.1, from pixiv, is Apache 2.0; gltf 1.4.1 is MIT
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
  Compose and Slint can report them cheaply as they change.
- That the three first figures, with their still pictures, add about 30
  MB to the app.

## Open questions

- Agree to the proposal: the two crates, what a client gives and gets,
  the fallbacks, accessibility, the tests, and the order of the build; and
  the proposals in [figure data](figure-data.md),
  [animation](animation.md) and [rendering](rendering.md). The proposals
  in [standards](standards.md) have questions of their own there.
- Which tablet is the reference "old tablet" for the budget and the frame
  rates? The proposal assumes an Android tablet of about 2016 with an
  OpenGL ES 3.0 graphics chip. If the owner has one, it is the one to
  measure on.
- What does a touch on the figure do: nothing, a small reaction, or does
  it start a conversation?
