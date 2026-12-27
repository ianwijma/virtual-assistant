//! What a tag does: held expressions, played gestures and computed motions, laid over the pose.

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
use std::path::Path;

use heem_protocol::figure::{ExpressionWeight, Pose};

use super::flight::Flight;
use super::tags::{ParsedTags, TagDef, open_zip, read_entry};
use crate::clip::HumanoidClip;
use crate::drivers::ease;
use crate::error::FigureError;
use crate::math::{Quat, quat_multiply, quat_slerp};

/// An expression comes in over this long, in seconds.
pub const EXPRESSION_IN_SECONDS: f64 = 0.14;
/// An expression returns to neutral over this long, in seconds.
pub const EXPRESSION_OUT_SECONDS: f64 = 0.42;
/// A gesture comes in and goes out over this long, in seconds.
pub const GESTURE_FADE_SECONDS: f64 = 0.24;
/// Actions go out over this long when the person talks over the figure, in seconds.
pub const INTERRUPT_SECONDS: f64 = 0.14;
/// How long an expression fired after the answer is held when it names no `hold`.
const AFTER_ANSWER_HOLD_SECONDS: f64 = 1.5;

// Computed motions. A starting point, to be tuned.
/// The bones of the head channel, which a computed nod or shake swings.
const HEAD_CHANNEL: &[&str] = &["head", "neck"];
const SHAKE_DEGREES: f64 = 2.0;
const SHAKE_HERTZ: f64 = 8.0;
const SHAKE_SECONDS: f64 = 1.0;
const NOD_DEGREES: f64 = 10.0;
const NOD_CYCLES: f64 = 2.0;
const NOD_SECONDS: f64 = 0.8;
const HEAD_SHAKE_DEGREES: f64 = 14.0;
const HEAD_SHAKE_HALF_SWINGS: f64 = 3.0;
const HEAD_SHAKE_SECONDS: f64 = 0.9;
const EYE_ROLL_RADIUS: f64 = 0.3;
const EYE_ROLL_SECONDS: f64 = 0.8;
const EYE_ROLL_IN_SECONDS: f64 = 0.15;
const EYE_ROLL_BACK_SECONDS: f64 = 0.24;

/// When an expression ends by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// With the reply: when the state leaves Speaking.
    Reply,
    /// With the refusal: when the state leaves Refusing.
    Refusal,
    /// Only by its hold, or by the next expression.
    Free,
}

/// A motion the core computes instead of playing a clip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComputedKind {
    /// The chest's quick shake of a laugh.
    LaughShake,
    /// The eyes travel up and round.
    EyeRoll,
    /// A short, fading nod of the head.
    Nod,
    /// A short, fading shake of the head.
    HeadShake,
}

impl ComputedKind {
    /// The kind a manifest names, if the core knows it.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "laugh-shake" => Some(Self::LaughShake),
            "eye-roll" => Some(Self::EyeRoll),
            _ => None,
        }
    }

    /// The computed motion of a tag. The tags `nod` and `shake` are always computed; the
    /// manifest's clips for them are only a reference. Any other tag names its own.
    pub fn for_tag(tag: &TagDef) -> Option<Self> {
        match tag.name.as_str() {
            "nod" => Some(Self::Nod),
            "shake" => Some(Self::HeadShake),
            _ => tag.computed.as_deref().and_then(Self::from_name),
        }
    }

    /// Whether this is a swing of the head, which takes the place of the tag's clip.
    fn is_head_swing(self) -> bool {
        matches!(self, Self::Nod | Self::HeadShake)
    }

    fn seconds(self) -> f64 {
        match self {
            Self::LaughShake => SHAKE_SECONDS,
            Self::EyeRoll => EYE_ROLL_SECONDS + EYE_ROLL_BACK_SECONDS,
            Self::Nod => NOD_SECONDS,
            Self::HeadShake => HEAD_SHAKE_SECONDS,
        }
    }
}

/// A gesture clip with the bones it moves.
pub struct Gesture {
    pub clip: HumanoidClip,
    bones: BTreeSet<String>,
    /// How high the hips stand at rest, in metres.
    pub hips_rest_y: f64,
}

/// The bones a channel moves (animation.md "Channels").
fn channel_bones(channel: &str) -> Vec<String> {
    let arm = |side: &str| {
        ["Shoulder", "UpperArm", "LowerArm", "Hand"]
            .map(|part| format!("{side}{part}"))
            .to_vec()
    };
    let names: Vec<String> = match channel {
        "head" => vec!["head".into(), "neck".into()],
        "right-arm" => arm("right"),
        "left-arm" => arm("left"),
        "spine" | "body" => vec!["spine".into(), "chest".into(), "upperChest".into()],
        "legs" => ["left", "right"]
            .iter()
            .flat_map(|side| {
                ["UpperLeg", "LowerLeg", "Foot"]
                    .into_iter()
                    .map(move |part| format!("{side}{part}"))
            })
            .collect(),
        _ => Vec::new(),
    };
    names
}

/// Loads every gesture clip the tags name, by the path the zip gives. A clip that is not in
/// the zip is skipped, so its tag falls back.
pub fn load_gestures(
    package_bytes: &[u8],
    parsed: &ParsedTags,
    hips_rest_y: f64,
) -> Result<BTreeMap<String, Gesture>, FigureError> {
    let mut archive = open_zip(package_bytes)?;
    let mut gestures = BTreeMap::new();
    for path in parsed.tags.iter().filter_map(|tag| tag.clip.as_ref()) {
        if gestures.contains_key(path) {
            continue;
        }
        let Some(bytes) = read_entry(&mut archive, path) else {
            continue;
        };
        let clip = HumanoidClip::from_vrma(path, &bytes, hips_rest_y)?;
        let stem = Path::new(path)
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or_default();
        let channels = parsed
            .clip_channels
            .get(stem)
            .filter(|list| !list.is_empty());
        let bones: BTreeSet<String> = match channels {
            Some(list) => list
                .iter()
                .flat_map(|channel| channel_bones(channel))
                .collect(),
            None => clip.rotations.keys().cloned().collect(),
        };
        // A gesture never moves the hips; only a flight does.
        let bones = bones.into_iter().filter(|bone| bone != "hips").collect();
        gestures.insert(
            path.clone(),
            Gesture {
                clip,
                bones,
                hips_rest_y,
            },
        );
    }
    Ok(gestures)
}

/// A release in progress.
#[derive(Clone, Copy, Debug)]
struct Release {
    age: f64,
    seconds: f64,
    from_level: f64,
}

impl Release {
    fn factor(&self) -> f64 {
        1.0 - ease(self.age / self.seconds)
    }

    fn done(&self) -> bool {
        self.age >= self.seconds
    }
}

struct ExpressionAction {
    tag: String,
    /// The expression held. `None` for a `part` tag, which only sets drivers.
    expression: Option<String>,
    weight: f64,
    /// Seconds before it goes out. A `part` tag without `hold` ends with the reply, as an
    /// expression does.
    hold: Option<f64>,
    scope: Scope,
    /// A later expression tag takes this one's place.
    replaceable: bool,
    /// Driver values the tag sets while it plays.
    set: BTreeMap<String, f64>,
    age: f64,
    release: Option<Release>,
}

impl ExpressionAction {
    fn level(&self) -> f64 {
        match &self.release {
            None => ease(self.age / EXPRESSION_IN_SECONDS),
            Some(release) => release.from_level * release.factor(),
        }
    }

    fn release(&mut self, seconds: f64) {
        if self.release.is_none() {
            self.release = Some(Release {
                age: 0.0,
                seconds,
                from_level: self.level(),
            });
        }
    }

    fn advance(&mut self, dt: f64) {
        self.age += dt;
        if let Some(release) = &mut self.release {
            release.age += dt;
        } else if self.hold.is_some_and(|hold| self.age >= hold) {
            self.release(EXPRESSION_OUT_SECONDS);
        }
    }
}

struct GestureAction {
    tag: String,
    clip: String,
    duration: f64,
    /// Driver values the tag sets while it plays.
    set: BTreeMap<String, f64>,
    age: f64,
    release: Option<Release>,
}

impl GestureAction {
    fn level(&self) -> f64 {
        match &self.release {
            None => ease(self.age / GESTURE_FADE_SECONDS)
                .min(ease((self.duration - self.age) / GESTURE_FADE_SECONDS)),
            Some(release) => release.from_level * release.factor(),
        }
    }
}

struct ComputedAction {
    tag: String,
    kind: ComputedKind,
    /// Driver values the tag sets while it plays.
    set: BTreeMap<String, f64>,
    age: f64,
    release: Option<Release>,
}

impl ComputedAction {
    fn level(&self) -> f64 {
        let envelope = match self.kind {
            ComputedKind::LaughShake => (1.0 - self.age / SHAKE_SECONDS).clamp(0.0, 1.0),
            ComputedKind::Nod | ComputedKind::HeadShake => ease(self.age / GESTURE_FADE_SECONDS)
                .min(ease(
                    (self.kind.seconds() - self.age) / GESTURE_FADE_SECONDS,
                )),
            ComputedKind::EyeRoll if self.age < EYE_ROLL_SECONDS => {
                ease(self.age / EYE_ROLL_IN_SECONDS)
            }
            ComputedKind::EyeRoll => {
                1.0 - ease((self.age - EYE_ROLL_SECONDS) / EYE_ROLL_BACK_SECONDS)
            }
        };
        envelope * self.release.map_or(1.0, |release| release.factor())
    }
}

/// The angle of a head swing in radians: `half_swings` half-waves over `seconds`, with an
/// amplitude that fades linearly to 0, and the gesture's fade in and out.
fn swing(degrees: f64, half_swings: f64, seconds: f64, action: &ComputedAction) -> f64 {
    let progress = (action.age / seconds).clamp(0.0, 1.0);
    degrees.to_radians() * (PI * half_swings * progress).sin() * (1.0 - progress) * action.level()
}

/// What firing a tag came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fired {
    /// Something started.
    Played,
    /// The same tag is still playing.
    Ignored,
    /// The gesture came too late and was dropped, and nothing else played.
    DroppedLate,
}

/// Everything that is playing on top of the state's pose.
#[derive(Default)]
pub struct Actions {
    expressions: Vec<ExpressionAction>,
    gestures: Vec<GestureAction>,
    computed: Vec<ComputedAction>,
    /// The body is off the floor. It goes on under a gesture that starts meanwhile.
    flight: Option<Flight>,
    /// Counts the answers.
    answer: u64,
}

impl Actions {
    /// A new answer starts. A flight tag in it takes over a flight of the answer before.
    pub fn start_answer(&mut self) {
        self.answer += 1;
    }

    /// Moves only the flight on, by time that passed without a frame.
    pub fn advance_flight(&mut self, seconds: f64) {
        if let Some(flight) = &mut self.flight {
            flight.advance(seconds);
        }
        self.flight.take_if(|flight| flight.has_landed());
    }

    /// Whether the tag is playing now. A flight counts within its own answer.
    fn is_active(&self, tag: &str) -> bool {
        self.flight.as_ref().is_some_and(|flight| {
            flight.tag == tag && flight.answer == self.answer && !flight.is_landing()
        }) || self
            .expressions
            .iter()
            .any(|action| action.tag == tag && action.release.is_none())
            || self
                .gestures
                .iter()
                .any(|action| action.tag == tag && action.release.is_none())
            || self
                .computed
                .iter()
                .any(|action| action.tag == tag && action.release.is_none())
    }

    /// Starts a tag. A `late` gesture is not played; its expression still is.
    pub fn fire(
        &mut self,
        tag: &TagDef,
        scope: Scope,
        late: bool,
        gestures: &BTreeMap<String, Gesture>,
    ) -> Fired {
        if self.is_active(&tag.name) {
            return Fired::Ignored;
        }
        let moves = matches!(tag.kind.as_str(), "gesture" | "reaction");
        let from_level = self.flight.as_ref().map_or(0.0, Flight::level);
        if moves
            && let Some(flight) = Flight::take_off(tag, scope, self.answer, from_level, gestures)
        {
            if late {
                return Fired::DroppedLate;
            }
            self.flight = Some(flight);
            return Fired::Played;
        }
        let computed = ComputedKind::for_tag(tag).filter(|_| moves);
        // A computed swing of the head takes the place of the clip.
        let clip = tag.clip.as_ref().filter(|path| {
            moves
                && gestures.contains_key(*path)
                && !computed.is_some_and(ComputedKind::is_head_swing)
        });
        let clip_seconds = clip.map(|path| gestures[path].clip.duration);
        let motion_seconds = match (clip_seconds, computed) {
            (Some(clip), Some(kind)) => Some(clip.max(kind.seconds())),
            (Some(clip), None) => Some(clip),
            (None, Some(kind)) => Some(kind.seconds()),
            (None, None) => None,
        };
        if motion_seconds.is_some() && !late {
            if let (Some(path), Some(seconds)) = (clip, clip_seconds) {
                for old in &mut self.gestures {
                    if old.release.is_none() {
                        old.release = Some(Release {
                            age: 0.0,
                            seconds: GESTURE_FADE_SECONDS,
                            from_level: old.level(),
                        });
                    }
                }
                self.gestures.push(GestureAction {
                    tag: tag.name.clone(),
                    clip: path.clone(),
                    duration: seconds,
                    set: tag.set.clone(),
                    age: 0.0,
                    release: None,
                });
            }
            if let Some(kind) = computed {
                self.computed.push(ComputedAction {
                    tag: tag.name.clone(),
                    kind,
                    set: tag.set.clone(),
                    age: 0.0,
                    release: None,
                });
            }
        }
        if let Some(expression) = &tag.expression {
            // A gesture holds its expression while it plays; any other tag holds it as asked.
            let replaceable = tag.kind != "gesture";
            let hold = if replaceable {
                tag.hold
            } else {
                motion_seconds.or(tag.hold)
            };
            let hold = hold.or((scope == Scope::Free).then_some(AFTER_ANSWER_HOLD_SECONDS));
            if replaceable {
                for old in self.expressions.iter_mut().filter(|old| old.replaceable) {
                    old.release(EXPRESSION_OUT_SECONDS);
                }
            }
            self.expressions.push(ExpressionAction {
                tag: tag.name.clone(),
                expression: Some(expression.clone()),
                weight: tag.weight,
                hold,
                scope,
                replaceable,
                set: tag.set.clone(),
                age: 0.0,
                release: None,
            });
        } else if tag.kind == "part" {
            // A part tag only sets drivers for its hold; it ends with the reply when it has none.
            let hold = tag
                .hold
                .or((scope == Scope::Free).then_some(AFTER_ANSWER_HOLD_SECONDS));
            self.expressions.push(ExpressionAction {
                tag: tag.name.clone(),
                expression: None,
                weight: 1.0,
                hold,
                scope,
                replaceable: false,
                set: tag.set.clone(),
                age: 0.0,
                release: None,
            });
            return Fired::Played;
        }
        if motion_seconds.is_some() && late && tag.expression.is_none() {
            Fired::DroppedLate
        } else {
            Fired::Played
        }
    }

    /// Releases the expressions of `scope`, returning them to neutral over `seconds`.
    pub fn end_scope(&mut self, scope: Scope, seconds: f64) {
        for action in self.expressions.iter_mut().filter(|a| a.scope == scope) {
            action.release(seconds);
        }
        if scope == Scope::Reply
            && let Some(flight) = &mut self.flight
        {
            flight.end_with_reply();
        }
    }

    /// Brings the body down to the floor, softly but soon.
    pub fn land(&mut self) {
        if let Some(flight) = &mut self.flight {
            flight.land_quickly();
        }
    }

    /// Releases everything over `seconds`. A figure in the air takes longer to land.
    pub fn release_all(&mut self, seconds: f64) {
        self.land();
        for action in &mut self.expressions {
            action.release(seconds);
        }
        for action in &mut self.gestures {
            if action.release.is_none() {
                action.release = Some(Release {
                    age: 0.0,
                    seconds,
                    from_level: action.level(),
                });
            }
        }
        for action in &mut self.computed {
            if action.release.is_none() {
                action.release = Some(Release {
                    age: 0.0,
                    seconds,
                    from_level: 1.0,
                });
            }
        }
    }

    /// Moves time on and removes what has finished.
    pub fn advance(&mut self, dt: f64) {
        self.advance_flight(dt);
        for action in &mut self.expressions {
            action.advance(dt);
        }
        self.expressions
            .retain(|action| !action.release.is_some_and(|release| release.done()));
        for action in &mut self.gestures {
            action.age += dt;
            if let Some(release) = &mut action.release {
                release.age += dt;
            }
        }
        self.gestures.retain(|action| {
            action.age < action.duration && !action.release.is_some_and(|release| release.done())
        });
        for action in &mut self.computed {
            action.age += dt;
            if let Some(release) = &mut action.release {
                release.age += dt;
            }
        }
        self.computed.retain(|action| {
            action.age < action.kind.seconds()
                && !action.release.is_some_and(|release| release.done())
        });
    }

    /// The tag of the expression held now.
    pub fn expression_tag(&self) -> Option<String> {
        self.expressions
            .iter()
            .rfind(|action| action.release.is_none() && action.expression.is_some())
            .map(|action| action.tag.clone())
    }

    /// The tag of the gesture playing now.
    pub fn gesture_tag(&self) -> Option<String> {
        self.gestures
            .iter()
            .rfind(|action| action.release.is_none())
            .map(|action| action.tag.clone())
            .or_else(|| {
                self.computed
                    .iter()
                    .rfind(|action| action.release.is_none())
                    .map(|action| action.tag.clone())
            })
            .or_else(|| self.flight.as_ref().map(|flight| flight.tag.clone()))
    }

    /// The driver values a playing tag sets, and how strongly: the weight of its expression or
    /// gesture. With several, the strongest wins; a later one wins a tie. `None` when no
    /// playing tag sets a driver.
    pub fn driver_set(&self) -> Option<(&BTreeMap<String, f64>, f64)> {
        // A figure in the air keeps beating its wings, whatever else it does.
        if let Some(flight) = self.flight.as_ref().filter(|flight| !flight.set.is_empty()) {
            return Some((&flight.set, flight.level()));
        }
        let expressions = self
            .expressions
            .iter()
            .map(|a| (&a.set, (a.weight * a.level()).clamp(0.0, 1.0)));
        let gestures = self.gestures.iter().map(|a| (&a.set, a.level()));
        let computed = self.computed.iter().map(|a| (&a.set, a.level()));
        let mut best: Option<(&BTreeMap<String, f64>, f64)> = None;
        for (set, weight) in expressions.chain(gestures).chain(computed) {
            if !set.is_empty() && best.is_none_or(|(_, strongest)| weight >= strongest) {
                best = Some((set, weight));
            }
        }
        best
    }

    /// How far the eyes are pushed off the gaze point by an eye roll.
    pub fn eye_roll_offset(&self) -> [f64; 3] {
        let mut offset = [0.0; 3];
        for action in self
            .computed
            .iter()
            .filter(|action| action.kind == ComputedKind::EyeRoll)
        {
            let angle = PI * (action.age / EYE_ROLL_SECONDS).min(1.0);
            let level = action.level();
            offset[0] += EYE_ROLL_RADIUS * angle.cos() * level;
            offset[1] += EYE_ROLL_RADIUS * angle.sin() * level;
        }
        offset
    }

    /// Lays the actions over the pose the runtime made. `beat_seconds` is the time the drivers
    /// of the tags beat by.
    pub fn overlay(
        &self,
        pose: &mut Pose,
        gestures: &BTreeMap<String, Gesture>,
        beat_seconds: f64,
    ) {
        if let Some(flight) = &self.flight {
            flight.overlay(pose, gestures, beat_seconds);
        }
        for action in &self.gestures {
            let level = action.level();
            let Some(gesture) = gestures.get(&action.clip) else {
                continue;
            };
            if level <= 0.0 {
                continue;
            }
            for (bone, target) in gesture.clip.sample(action.age, false).rotations {
                if !gesture.bones.contains(&bone) {
                    continue;
                }
                if let Some(pose_bone) = pose.bones.iter_mut().find(|b| b.bone == bone) {
                    let from: Quat = pose_bone.rotation.map(f64::from);
                    pose_bone.rotation = quat_slerp(from, target, level).map(|v| v as f32);
                }
            }
        }
        for action in &self.computed {
            // The bone, the axis index (x, y) and the angle in radians.
            let (bones, axis, angle) = match action.kind {
                ComputedKind::LaughShake => (
                    &["chest"][..],
                    0,
                    SHAKE_DEGREES.to_radians()
                        * (2.0 * PI * SHAKE_HERTZ * action.age).sin()
                        * action.level(),
                ),
                ComputedKind::Nod => (
                    HEAD_CHANNEL,
                    0,
                    swing(NOD_DEGREES, NOD_CYCLES * 2.0, NOD_SECONDS, action),
                ),
                ComputedKind::HeadShake => (
                    HEAD_CHANNEL,
                    1,
                    swing(
                        HEAD_SHAKE_DEGREES,
                        HEAD_SHAKE_HALF_SWINGS,
                        HEAD_SHAKE_SECONDS,
                        action,
                    ),
                ),
                ComputedKind::EyeRoll => continue,
            };
            // The angle is the total swing: the bones share it, as each inherits its parent's turn.
            let angle = angle / bones.len() as f64;
            let mut turn: Quat = [0.0, 0.0, 0.0, (angle / 2.0).cos()];
            turn[axis] = (angle / 2.0).sin();
            for bone in bones {
                if let Some(target) = pose.bones.iter_mut().find(|b| b.bone == *bone) {
                    let rotation = quat_multiply(target.rotation.map(f64::from), turn);
                    target.rotation = rotation.map(|v| v as f32);
                }
            }
        }
        for action in &self.expressions {
            let Some(expression) = &action.expression else {
                continue;
            };
            let weight = (action.weight * action.level()).clamp(0.0, 1.0) as f32;
            match pose.expressions.iter_mut().find(|e| &e.name == expression) {
                Some(existing) => existing.weight = existing.weight.max(weight),
                None => pose.expressions.push(ExpressionWeight {
                    name: expression.clone(),
                    weight,
                }),
            }
        }
    }
}
