# Animation

How the character moves: the layers of movement and how they blend, which
movement is authored and which is computed, and the small behaviour layer
that turns the screen and the conversation into goals. Part of
[the figure framework](README.md).

Status: agreed by the owner. Nothing here is built yet. Details can still
change while it is built. It refines the layers set out in
[character control](../voice/character-control.md) and keeps their
rules.

## Design

- **The character walks; it never jumps.** When something appears on
  the screen, it walks to where it is in view again. With reduced motion
  it fades to its new place instead. See
  [assistant visuals](../../visual/assistant-visuals.md).
- **It becomes smaller by walking away,** deeper into the room, and
  larger by coming closer.
- **The model chooses what the character means to do, and the system
  chooses where.** A movement tag, such as coming closer or looking at
  what it shows, is turned into a place and a path that fit the screen. See [character control](../voice/character-control.md).
- **Movement follows the content and the screen.** A few clips are
  authored; the rest is computed: walking to stay in view, turning to a
  card and looking at it, reacting to what is shown, and fitting each
  view.
- **The character has a behaviour of its own,** run by the behaviour
  layer on the device. It walks about, looks around and does its own
  thing. After a long time with nothing happening, such as half an hour,
  it may sleep for a few minutes and wake again. When someone starts to
  talk to it, it turns, looks at them, may smile, and listens. See
  [character](../voice/character.md).
- **A figure sleeps standing, with its head bowed,** as built. Its sleep
  clip is that pose, for all three figures.
- **The arms are short, as built,** and that is accepted. Pointing uses a
  turn or lean of the body, the arm and a pointing hand.
- **The bee's wings beat five times a second, with no blur,** as built, so
  that they never strobe at 30 or 15 frames a second. A blur on the wing
  may come later.
- **All three figures walk on their legs,** as built. Hovering, for the
  bee, and flying, for the butterfly, are tags of their own. Whether
  they fly from place to place is left for later.
- **A figure that flies leaves the ground,** on the spot, for as long as it
  talks: at least 3 and at most 8 seconds. It takes off and lands softly,
  and can wave or laugh meanwhile. When someone talks over it, when the
  answer is cut short, or when it falls asleep, it lands sooner. A flight
  follows real time, also on a slow device and while the page is hidden, so
  the figure always comes down. With reduced motion it flies too.
- **A soft shadow lies on the ground under it,** only while it is up.
- **The camera steps back a little** when the wings or feelers would leave
  the picture, so the canvas keeps its size. In a folded call the camera
  goes up with the face.
- **The axolotl does not fly or float.** Asked to fly or swim, it swishes
  its tail.
- **A figure in a pose of one frame, such as listening, goes on living.**
  Reading: the movement of its idle clip is added to the pose, a small shift
  of weight, and its idle beats go on, such as the wings and the gills. Only
  a muted figure is held still.
- **A figure that is made during a conversation starts in the state the
  device is in,** and `voice.closed` brings it back to idle: the server sends
  no state after it.

## The layers

The pose of a frame is built in two stacks, one for the bones and one for
the face. Each layer works on the result of the layers before it.

```text
 bones                                   face (weights of shapes)
 ─────                                   ────────────────────────
 1 base        state clip or pose        a  expression   from the state,
 2 locomotion  walk, by speed                            a tag or a reaction
 3 action      gestures and reactions,   b  blink        automatic, gives way
               from tags and events      c  gaze         eyes, from look-at
 4 life        breathing, sway (added)   d  mouth        loudness of the voice
 5 aim         look, turn, point
 6 parts       drivers: beat, open,      overrides from the expression
               hover                     damp or block b, c and d
 7 constraints VRM node constraints
 8 springs     VRM spring bones, last
                         │                           │
                         └──────────▶ pose ◀─────────┘
```

| Layer | Driven by | Examples | Blends as |
|---|---|---|---|
| 1. Base | The state of the device | Idle, listening, thinking, asleep | A cross-fade between clips |
| 2. Locomotion | The behaviour layer's place, and the path to it | Walking to a free place | Over the base, on the legs and the root |
| 3. Action | Tags and system events | A wave, a laugh, pointing at a ringing timer | Over the layers below, on its channels only |
| 4. Life | The device, always | Breathing, a slight sway | Added on top |
| 5. Aim | The behaviour layer's targets | Looking at a card, turning to it, pointing at it | Computed from the pose so far |
| 6. Parts | Drivers in the manifest, set by tags, states and speed | Wings beat, gills flare, the tail swishes, a hover bob | Set or added, per driver |
| 7. Constraints | The figure file | Twist bones, if a figure has them | As VRM defines |
| 8. Springs | The pose so far | Feelers, gills, a tail and wing tips that swing | Simulated last |

This is the order three-vrm uses too: the humanoid, look-at,
expressions, node constraints, then spring bones. three-vrm draws the
figure and has its own spring bones and look-at. The `figure` crate,
compiled to WebAssembly and run in the page, works out layers 1 to 7 and
hands over the bones and the face's weights each frame. three-vrm runs
layer 8, the springs, and applies look-at for the eyes, as the last step
of its own update. Clips move only the first bone of each spring chain.

The six layers of [character control](../voice/character-control.md) map
onto these: state is the base; movement is locomotion and turning;
reaction and tag share the action layer, and their order is decided by
priority; mouth is the mouth; automatic life is life, blink, gaze and the
springs.

## Channels

An action claims the channels it needs and leaves the rest to the layers
below, as [character control](../voice/character-control.md) says.
That file names four channels: the face, the head, the arms and the
whole body. Walking and the figures' parts need finer ones:

| Channel | Bones or weights |
|---|---|
| Face | Expressions, blink, the mouth |
| Eyes | Gaze |
| Head | Head, neck |
| Left arm, right arm | Shoulder, upper arm, lower arm, hand, each side apart |
| Body | Spine, chest, and the hips' rotation |
| Legs | Upper leg, lower leg, foot |
| Root | Where the figure stands and which way it faces |
| Each part | Its own extra bones: wings, feelers, gills, tail, a prop |

- **A clip's channels are found from the bones it moves.** The manifest
  can narrow them, such as a wave that should claim only the right arm.
- **A wave with one arm leaves the other arm free,** so the character can
  wave while it points.

## Blending and interruption

**Times follow the motion tokens** of [motion](../../visual/motion.md):

| Change | Time |
|---|---|
| An expression comes in | Fast, 140 ms |
| A gesture comes in or goes out; the gaze moves to a new target | Base, 240 ms |
| A change of state; starting or stopping walking; an expression returns to neutral | Slow, 420 ms |

**Blending.** Each bone's rotation is blended from the layers below to
the layer's own, by the layer's weight on that bone's channel. A layer
that adds, such as breathing, adds its change from its own rest. Every
weight eases in and out, so nothing starts or stops with a jerk.

**Interruption, keeping the rules of
[character control](../voice/character-control.md):**

- **A higher priority takes the channel.** The order is a timer or alarm
  that rings, then a tag during speech, then any other reaction, then the
  state. What is playing on that channel goes out over the Base time.
- **A tag is late or not at all.** A gesture that cannot start within 0.5
  seconds of its place in the speech is dropped. An expression on the
  face still plays.
- **A reaction from the system may wait longer,** up to 2 seconds, since
  it is not tied to a word.
- **The same tag again, while it plays, is ignored,** so that a weak model
  cannot make the character twitch.
- **The person acting wins.** Talking over the assistant puts the
  character in listening at once: tags not yet played are dropped,
  actions go out over the Fast time, and the mouth closes.
- **Walking holds the legs and the root.** A gesture that needs them waits
  or is dropped, as above.

## Authored clips and computed motion

**Authored** means made by hand in Blender, as a clip. **Computed** means
made by the framework from a few numbers, each frame.

| Movement | Authored or computed | How |
|---|---|---|
| Poses and loops of the states | Authored | VRM Animation clips; a pose is a clip of one frame |
| Gestures, such as a wave | Authored | VRM Animation clips |
| Nod, shake | Computed | A short, fading swing of the head, added on the head channel |
| Eye roll | Computed | A path of the gaze up and round |
| A laugh's shake | Computed | A small, quick shake of the chest, with the happy expression |
| Looking at something | Computed | The eyes through VRM's look-at, and what the eyes cannot reach shared out to the head, neck and chest |
| Turning | Computed | The root turns towards where it walks, to a card that appears, and back to the person |
| Pointing | Computed | The shoulder and upper arm aim at the target, the lower arm nearly straight |
| Walking | Authored cycle, computed path | The cycle plays at the speed of the path, so the feet do not slide |
| Hovering and flying, where a figure has them as tags | Authored pose and bob, computed lift | The clip loops under the other gestures. The tag's `lift` in the manifest is how many metres it rises on top of the clip. The body bobs with the beat of the wings |
| Wings, gills, tail | Computed | Drivers; see [figure data](figure-data.md) |
| Breathing, blinking | Computed | A slow swell of the chest; a blink every few seconds, at random |
| Swinging parts | Computed | VRM spring bones, run by three-vrm |

**Details that matter:**

- **Look-at is shared.** The eyes turn first, within the figure's limits
  from VRM's look-at. What is left is shared about 60 to 30 to 10 between
  the head, the neck and the chest, within limits, so that the head never
  turns further than a head can. The gaze moves to a new target without
  overshoot.
- **The character faces the person while it talks.** It turns towards a
  card for a moment and back again. It never shows its back while it
  speaks.
- **Pointing is aim, not full reach,** in the first release. A chibi's
  arm is short, so aiming the upper arm reads as pointing. Proper reach,
  with the elbow placed, can come later.
- **No foot placement.** The floor is flat, and matching the walk cycle
  to the speed is enough. Feet that settle on uneven ground are not
  needed.
- **A beat is kept slower than the frames.** A wing that beats faster
  than a third of the frame rate would seem to stand still or run
  backwards. At 30 frames a second a beat is at most 10 a second, and at
  15 at most 5. A bee's buzz is drawn as a beat at that limit, five a
  second, with no blur, not as two hundred beats a second.
- **Springs run at a fixed step** of 60 a second, whatever the frame
  rate (the figure view steps three-vrm's springs by it), so they swing the same on every device. They are measured from
  the hips, so that walking does not whip them, and they are reset to
  rest when the figure is loaded or fades to a new place.
- **The blink:** the first blink comes 1.5 s after the figure loads, then
  one every 2 to 6 s, picked at random from the seeded generator. A blink
  takes 0.18 s, closing and opening along half a sine wave.
- **Loudness opens the mouth** on the `aa` shape. The loudness is the RMS
  of the last 21 ms of the sound at the playback position. The mouth opens
  by `(loudness - 0.01) × 7`, kept between 0 and 1. Each frame it closes a
  share of the gap to that value, 18 × the frame time and at most the
  whole gap, so it opens and closes smoothly.
- **Where the device plays the speech, it tells the page only how loud it
  is,** never the sound. Just before each `voice.played`, every 100 ms,
  the page gets `voice.speech_loudness`: the RMS of each 20 ms frame, from
  the place that is heard to 400 ms further on. The mouth takes the frame
  at the playback position. It closes in a pause, when playback stops, and
  when the next report is late, so a lost connection never leaves it open.
  It works the same for every voice, a cloud voice and a spoken
  notification included, on the desktop and on Android.
- **A state clip that does not loop holds its last frame** until the state
  changes, such as the axolotl's `listen` (`loops = false`).
- **The 420 ms fade between two states runs along smoothstep:** it starts
  slowly, runs fastest in the middle and ends slowly. The outgoing clip
  keeps playing during the fade.

## The behaviour layer

The behaviour layer turns what is happening into goals. It is small: a
table of rules, not a planner and not a tree of behaviours.

**What it reads,** each with the time it happened:

- The device's state with its flags, and tag events, from the server,
  as in [character](../voice/character.md). System events follow from
  these and from what the device knows itself.
- The layout and what was just shown, from the client.
- Whether speech is playing, from the audio position.
- The view, reduced motion, and whether the room is dark.

**What it gives:** goals for the layers.

```rust
enum Goal {
    Place { spot: FloorSpot },              // where to stand; locomotion gets there
    Face { toward: Target },                // which way to turn
    LookAt { target: Target, until: Time },
    PointAt { target: Target, until: Time },
    Play { action: ActionId },              // a gesture or reaction
    Hold { expression: ExpressionId, until: Time },
    SetDriver { name: DriverId, value: f32, until: Time },
}

enum Target {
    Person,                                 // out of the screen, towards whoever is in front
    Region(RegionId),                       // a card, the column, a timer
    Point(ScenePoint),
}
```

**The rules:**

| When | Goals |
|---|---|
| Something is shown, such as a card | Look at it for about 1.5 seconds, turning a little towards it. The character stands still, and a card never covers its head (decisions 357 and 358) |
| Where the character stands is left out of view by something other than a card, such as a sheet or a change of layout | Walk to the nearest free place |
| A timer or alarm rings | Point at its card while it rings, and look between the card and the person |
| The assistant speaks | Face the person and look at them; glance at the card shown in this reply as the reply starts |
| The device listens | Face the person, lean in, look at them |
| Someone starts to talk to it | Turn to them, look at them, perhaps smile, and listen |
| A movement tag | The tag's meaning turned into a place or a target: coming closer moves to the front of the depth range, stepping back to the back, pacing walks a short way and back, looking at what it shows looks at the focus |
| The person touches the figure | A small reaction, such as a smile or a wave. It does not start listening or a conversation |
| Idle, nothing shown, on a stage | Now and then, every 20 to 60 seconds, a small walk within its home area, or a look around |
| Nothing has happened for a long time, such as half an hour | It may sleep for a few minutes, in the asleep pose, and wake again by itself |
| The room is dark | The asleep pose, and no wandering |
| Reduced motion | A new place is reached by a fade; no wandering |

**Finding a free place.** The layer tries places along the floor, at a
few depths within the manifest's range. For each it works out where the
figure would be on the screen, and scores it: overlap with any region
counts strongly against it; the distance to walk counts a little against
it; the view's own side, such as the left of the tablet's stage, and
being near what is shown count a little for it. Ties go to the first
place tried. Two rules keep it calm:

- **It moves only when it must:** when more than about 15% of the figure
  is covered, or a goal asks for it. A small change in the layout does
  not make it walk.
- **It waits for the layout to settle,** about 200 ms, so that a sheet
  that slides in is not chased.

**From the screen to the room.** The core owns the camera of each view.
The floor is a flat plane. A point on the screen is turned into a place on
that floor, or a target in the air in front of the figure, by the camera.

**The views:**

| View | Camera | What the character can do |
|---|---|---|
| Stage | The whole figure, from a little above, with depth | Everything |
| Standing | The whole figure, in a fixed place | Everything except walking; it turns, looks and points |
| Head | Framed on the head bone | The face, the gaze, and actions on the head; a gesture of the arms only in a folded call, partly in view |
| Portrait | Framed on the head, drawn once | Nothing; a still picture |

Tags that need what a view cannot show are left out of the prompt, as in
[character control](../voice/character-control.md). A call that is folded
to the head for a while is the exception: the prompt stays the same, and
the character still plays every tag, such as a wave with its hand partly
in view. See
[reply tags](../voice/reply-tags.md#the-offer-and-the-prompt-in-the-server).

**Deterministic and testable.** The behaviour layer and the layers are
one step: the state so far, plus the inputs up to a time, gives the next
state. The step is a fixed 60th of a second. Nothing inside reads the
clock or a shared random source; the random choices, such as when to
blink, come from a generator kept in the state, with a seed. A frame
shows the latest step. A test, or a developer replaying a bug, feeds a
script of timed inputs and gets the same goals and the same pose every
time on the same machine. Across machines numbers may differ in the last
digits, so tests compare within a small tolerance.

## The clips each figure needs

The first release needs few authored clips. Everything else is computed.

| Clip | Kind | Bee | Axolotl | Butterfly |
|---|---|---|---|---|
| Stand | Pose | Standing | Standing | Standing |
| Idle | Loop | A small shift of weight | A small shift of weight | Slow wing beats |
| Listen | Pose | Leaning in | Leaning in | Leaning in |
| Think | Loop | A hand at the chin | A hand at the chin | A hand at the chin |
| Asleep | Loop | Standing, head bowed | Standing, head bowed | Standing, head bowed |
| Walk | Loop | Walk | Walk | Walk |
| Wave | Gesture | One arm | One arm | One arm |
| Wind down | Gesture | A yawn and a stretch | A yawn and a stretch | A yawn and a stretch |

Eight clips a figure. How the states use them:

| State | Body | Face |
|---|---|---|
| Idle | Stand and idle | Neutral |
| Listening | Listen | Attentive, eyes on the person |
| Follow-up | Listen | Attentive, eyes on the person |
| Thinking | Think | Eyes up |
| Speaking | Stand and idle, with tags | The mouth |
| Muted | Stand, held still: no idle shifts or wandering | A closed mouth. The whole figure is drawn dimmer, as if the lights went off |
| Waiting | Think, at part weight | Eyes on the column |
| Not recognised, home not reachable | Stand, with a computed tilt of the head | Puzzled |
| Refusing | Stand, with a computed shake of the head | Sad |
| Ringing | Stand, pointing at the timer's card, as in the rules above | Eyes between the card and the person |
| Asleep | Asleep | Eyes closed |

The common tags take nothing extra: smile, sad, surprised and wink are
expressions; laugh, nod, shake and eye-roll are computed; think reuses
its clip. A figure's own tags, such as the bee's waggle dance, add a clip
each when they are made; spreading wings, flaring gills and swishing a
tail are drivers.

## Verified and assumed

Verified on 29 November 2026:

- three-vrm updates the humanoid, then look-at, then expressions, then
  node constraints, then spring bones. From its source.
- VRM's look-at turns a target into yaw and pitch, limits each by range
  maps, and drives either the eye bones or four gaze expressions. How the
  target is chosen is left to the application. From the specification.
- VRM's spring bones leave the simulation's step to the implementation.
  From the specification.

Assumed:

- That the timings and numbers above (0.5 seconds for a late tag, 15% of
  the figure covered, the 60 to 30 to 10 share of the gaze, half an hour
  before it may sleep) feel right.
  They are starting points, to be tuned on the tablet.
- That aiming the upper arm reads as pointing on a chibi's short arms.
- That eight clips a figure are enough for the character to feel alive,
  with the computed motion.

## Open questions

- How does the figure move while it listens?
  Reading: as while it is idle, on top of leaning in: a small shift of
  weight, and its wings or gills go on. Muted, it still stands still.
