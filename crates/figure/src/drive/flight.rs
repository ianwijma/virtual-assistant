//! A gesture that lifts the body off the floor: the butterfly flies, the bee hovers. It takes
//! off and lands softly, and stays up while the reply is spoken. It lies under the other
//! gestures, so the figure can wave while it is up.

use std::collections::BTreeMap;

use heem_protocol::figure::Pose;

use super::actions::{Gesture, Scope};
use super::tags::TagDef;
use crate::drivers::ease;
use crate::math::{Quat, quat_slerp};

/// Rising to the full height takes this long, in seconds.
const TAKE_OFF_SECONDS: f64 = 0.7;
/// Coming down takes this long, in seconds.
const LANDING_SECONDS: f64 = 0.8;
/// Coming down when the person talks over the figure, or when it falls asleep, in seconds.
const QUICK_LANDING_SECONDS: f64 = 0.5;
/// It stays up at least this long, also in a short reply, in seconds.
const SHORTEST_SECONDS: f64 = 3.0;
/// It stays up at most this long, also in a long reply, in seconds.
const LONGEST_SECONDS: f64 = 8.0;
/// The longest step it moves on by at once, in seconds.
const LONGEST_STEP_SECONDS: f64 = 0.1;

/// One flight, from the take-off to the end of the landing.
pub struct Flight {
    pub tag: String,
    /// The answer it took off in, as `Actions` counts them.
    pub answer: u64,
    /// The path of the clip, which loops while the figure is up.
    clip: String,
    /// Metres the body rises, on top of the lift in the clip.
    lift: f64,
    /// Driver values the tag sets while it is up.
    pub set: BTreeMap<String, f64>,
    /// Seconds since the take-off.
    age: f64,
    /// How far it was up at the start, when it takes off again before it has landed.
    from_level: f64,
    /// The reply has ended: it lands once it was up long enough.
    reply_over: bool,
    landing: Option<Landing>,
}

struct Landing {
    age: f64,
    seconds: f64,
    from_level: f64,
}

impl Flight {
    /// Takes off for `tag`, from the height of a flight before it. `None` for a tag that does
    /// not lift the body, or whose clip is not loaded.
    pub fn take_off(
        tag: &TagDef,
        scope: Scope,
        answer: u64,
        from_level: f64,
        gestures: &BTreeMap<String, Gesture>,
    ) -> Option<Self> {
        let lift = tag.lift?;
        let clip = tag
            .clip
            .as_ref()
            .filter(|path| gestures.contains_key(*path))?;
        Some(Self {
            tag: tag.name.clone(),
            answer,
            clip: clip.clone(),
            lift,
            set: tag.set.clone(),
            age: 0.0,
            from_level,
            reply_over: scope == Scope::Free,
            landing: None,
        })
    }

    pub fn is_landing(&self) -> bool {
        self.landing.is_some()
    }

    pub fn has_landed(&self) -> bool {
        self.landing
            .as_ref()
            .is_some_and(|landing| landing.age >= landing.seconds)
    }

    /// How far it is up, 0 to 1.
    pub fn level(&self) -> f64 {
        match &self.landing {
            None => self.from_level + (1.0 - self.from_level) * ease(self.age / TAKE_OFF_SECONDS),
            Some(landing) => landing.from_level * (1.0 - ease(landing.age / landing.seconds)),
        }
    }

    /// The reply is over: it lands as soon as it was up for the shortest time.
    pub fn end_with_reply(&mut self) {
        self.reply_over = true;
    }

    /// Lands now, softly but soon.
    pub fn land_quickly(&mut self) {
        self.land(QUICK_LANDING_SECONDS);
    }

    fn land(&mut self, seconds: f64) {
        if self.landing.is_none() {
            self.landing = Some(Landing {
                age: 0.0,
                seconds,
                from_level: self.level(),
            });
        }
    }

    /// Moves on `seconds`, in small steps, so that after a long pause it has landed too.
    pub fn advance(&mut self, seconds: f64) {
        let mut left = seconds;
        while left > 0.0 && !self.has_landed() {
            self.advance_a_little(left.min(LONGEST_STEP_SECONDS));
            left -= LONGEST_STEP_SECONDS;
        }
    }

    fn advance_a_little(&mut self, dt: f64) {
        self.age += dt;
        if let Some(landing) = &mut self.landing {
            landing.age += dt;
        } else if self.age >= LONGEST_SECONDS || (self.reply_over && self.age >= SHORTEST_SECONDS) {
            self.land(LANDING_SECONDS);
        }
    }

    /// Lifts the pose. `beat_seconds` is the time the tag's drivers beat by, so that the body
    /// rises with the stroke of the wings.
    pub fn overlay(
        &self,
        pose: &mut Pose,
        gestures: &BTreeMap<String, Gesture>,
        beat_seconds: f64,
    ) {
        let Some(gesture) = gestures.get(&self.clip) else {
            return;
        };
        let level = self.level();
        let sample = gesture.clip.sample(beat_seconds, true);
        for bone in &mut pose.bones {
            if let Some(target) = sample.rotations.get(&bone.bone) {
                let from: Quat = bone.rotation.map(f64::from);
                bone.rotation = quat_slerp(from, *target, level).map(|v| v as f32);
            }
        }
        let clip_rise = sample
            .hips_position
            .map_or(0.0, |hips| hips[1] - gesture.hips_rest_y);
        pose.hips_position[1] += ((clip_rise + self.lift) * level) as f32;
    }
}
