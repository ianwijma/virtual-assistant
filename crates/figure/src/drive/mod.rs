//! A figure driven by the server: the voice state, the tags of a reply and its speech go in,
//! the pose comes out.

mod actions;
mod character;
mod flight;
mod gaze;
mod set_drivers;
mod tags;
#[cfg(test)]
mod tests;
#[cfg(feature = "wasm")]
mod wasm;

use std::collections::{BTreeMap, BTreeSet};

use heem_protocol::character::{TagEvent, TagMoment};
use heem_protocol::figure::Pose;
use heem_protocol::voice::{DeviceState, VoiceState};
use serde::Serialize;

use actions::{
    Actions, EXPRESSION_OUT_SECONDS, Fired, Gesture, INTERRUPT_SECONDS, Scope, load_gestures,
};
use gaze::Gaze;
use set_drivers::SetDrivers;
use tags::{ParsedTags, TagTable, is_figure_tag, open_zip, read_entry};

pub use character::{CharacterRecord, FigureReference};

use crate::error::FigureError;
use crate::manifest::Manifest;
use crate::model::ModelRest;
use crate::package::FigurePackage;
use crate::runtime::FigureRuntime;

/// A gesture that fires later than this after its moment is dropped, in seconds.
const GESTURE_LATE_SECONDS: f64 = 0.5;
/// The state of a sleeping figure.
const ASLEEP_STATE: &str = "asleep";
/// How long the fade to the asleep pose and the last swing of the springs take together, in
/// seconds.
const FALL_ASLEEP_SECONDS: f64 = 2.0;
/// How many dropped tag names are remembered.
const DROPPED_TAGS_KEPT: usize = 32;

/// What the driver is doing, for a test page and tests.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DriveStatus {
    /// The state the figure is in.
    pub figure_state: String,
    /// The tag whose expression is held.
    pub expression: Option<String>,
    /// The tag whose gesture is playing.
    pub gesture: Option<String>,
    /// How many tags wait for their moment.
    pub queued_tags: usize,
    /// The tags that were dropped, newest last.
    pub dropped_tags: Vec<String>,
}

/// A tag that waits for its moment.
struct QueuedTag {
    tag: String,
    moment: TagMoment,
}

/// Drives one figure from the server's messages.
pub struct FigureDriver {
    runtime: FigureRuntime,
    model: Vec<u8>,
    state_names: Vec<String>,
    tags: TagTable,
    gestures: BTreeMap<String, Gesture>,
    actions: Actions,
    set_drivers: SetDrivers,
    gaze: Gaze,
    figure_state: String,
    /// The figure state for the last voice state, shown unless the figure sleeps.
    voice_figure_state: String,
    /// The device asks the figure to sleep while nothing goes on.
    asleep: bool,
    /// Material name to the PNG the chosen choices give it. Empty for the first choices,
    /// whose textures are in the model.
    chosen_textures: BTreeMap<String, Vec<u8>>,
    device_state: DeviceState,
    queue: Vec<QueuedTag>,
    /// The device cut its playback of this reply short: its tags are dropped.
    playback_stopped: bool,
    speech_rate: Option<f32>,
    /// The position the device last reported as heard in this reply, from its playback
    /// reports, not the page's run-on between reports. Cleared when a reply starts and when
    /// it ends.
    confirmed_heard_seconds: Option<f64>,
    /// How many characters of the reply text the page has shown, for a typed reply.
    /// None until the page reports a count: no transcript is shown, and the tags at a text
    /// offset wait for the end of the reply.
    shown_text_chars: Option<u32>,
    dropped_tags: Vec<String>,
}

fn remember_dropped(dropped_tags: &mut Vec<String>, tag: &str) {
    dropped_tags.push(tag.to_string());
    if dropped_tags.len() > DROPPED_TAGS_KEPT {
        dropped_tags.remove(0);
    }
}

/// Puts the chosen choice of every option first. An option or choice the manifest lacks is
/// ignored. Gives the texture path by material of the choices that are not the figure's own.
fn choose(manifest: &mut Manifest, options: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let mut texture_paths = BTreeMap::new();
    for option in &mut manifest.options {
        let chosen = options.get(&option.name).and_then(|name| {
            option
                .choices
                .iter()
                .position(|choice| choice.name == *name)
        });
        if let Some(index) = chosen {
            let choice = option.choices.remove(index);
            if index > 0 {
                texture_paths.extend(choice.textures.clone());
            }
            option.choices.insert(0, choice);
        }
    }
    texture_paths
}

/// Reads textures by material. One the package lacks is left out: that part keeps its colours.
fn read_textures(
    package_bytes: &[u8],
    paths: BTreeMap<String, String>,
) -> Result<BTreeMap<String, Vec<u8>>, FigureError> {
    let mut archive = open_zip(package_bytes)?;
    Ok(paths
        .into_iter()
        .filter_map(|(material, path)| Some((material, read_entry(&mut archive, &path)?)))
        .collect())
}

impl FigureDriver {
    /// Opens a package with every option on its first choice: the runtime, the tags and the
    /// gesture clips.
    pub fn from_zip(package_bytes: &[u8], seed: u64) -> Result<Self, FigureError> {
        let package = FigurePackage::from_zip(package_bytes)?;
        Self::build(package_bytes, package, seed)
    }

    /// Opens the package of an assistant's figure and applies the person's choices. The
    /// package must be the figure the record names. The record's version and hash are carried
    /// but not checked: the hash check needs the device's figure store, a later package.
    /// An option or choice the package lacks is ignored, so the first choice stays.
    pub fn for_character(
        package_bytes: &[u8],
        figure: &FigureReference,
        seed: u64,
    ) -> Result<Self, FigureError> {
        let mut package = FigurePackage::from_zip(package_bytes)?;
        if package.manifest.id != figure.id {
            return Err(FigureError::Manifest(format!(
                "the package is the figure \"{}\", but the assistant has \"{}\"",
                package.manifest.id, figure.id
            )));
        }
        let texture_paths = choose(&mut package.manifest, &figure.options);
        let chosen_textures = read_textures(package_bytes, texture_paths)?;
        let mut driver = Self::build(package_bytes, package, seed)?;
        driver.chosen_textures = chosen_textures;
        Ok(driver)
    }

    fn build(package_bytes: &[u8], package: FigurePackage, seed: u64) -> Result<Self, FigureError> {
        let rest = ModelRest::from_vrm(&package.manifest.model, &package.model)?;
        let hips_rest_y = rest.hips_position[1];
        let model = package.model.clone();
        let parsed = ParsedTags::from_zip(package_bytes)?;
        let gestures = load_gestures(package_bytes, &parsed, hips_rest_y)?;
        let loaded_clips: BTreeSet<String> = gestures.keys().cloned().collect();
        let set_drivers = SetDrivers::new(
            &package.manifest.drivers,
            &parsed.tags,
            rest.node_rotations.clone(),
        );
        let shown_parts: BTreeSet<String> = parsed.parts.iter().cloned().collect();
        let tags = TagTable::new(parsed.tags, &loaded_clips, shown_parts);
        let runtime = FigureRuntime::new(package, seed)?;
        let state_names = runtime.state_names();
        let mut gaze = Gaze::new(hips_rest_y);
        gaze.look_at_person(false);
        Ok(Self {
            figure_state: runtime.state().to_string(),
            voice_figure_state: runtime.state().to_string(),
            asleep: false,
            chosen_textures: BTreeMap::new(),
            runtime,
            model,
            state_names,
            tags,
            gestures,
            actions: Actions::default(),
            set_drivers,
            gaze,
            device_state: DeviceState::Idle,
            queue: Vec::new(),
            playback_stopped: false,
            speech_rate: None,
            confirmed_heard_seconds: None,
            shown_text_chars: None,
            dropped_tags: Vec::new(),
        })
    }

    /// The bytes of the `.vrm` model.
    pub fn model_bytes(&self) -> &[u8] {
        &self.model
    }

    /// The optional meshes to hide.
    pub fn hidden_parts(&self) -> Vec<String> {
        self.runtime.hidden_parts()
    }

    /// The textures of the chosen colours: material name to PNG.
    pub fn chosen_textures(&self) -> &BTreeMap<String, Vec<u8>> {
        &self.chosen_textures
    }

    /// The names of the states the figure has.
    pub fn state_names(&self) -> Vec<String> {
        self.state_names.clone()
    }

    /// Sets the parts of the figure the device shows, such as `arms`. A tag that needs a part
    /// that is not shown cannot be shown, and takes its fallback.
    pub fn set_shown_parts(&mut self, parts: Vec<String>) {
        self.tags.set_shown_parts(parts.into_iter().collect());
    }

    /// The figure state for a voice state. Muted wins over the device state. A state the
    /// figure lacks becomes `idle`.
    fn figure_state_for(&self, voice_state: &VoiceState) -> String {
        let wanted = if voice_state.muted {
            "muted"
        } else {
            match voice_state.state {
                DeviceState::Listening | DeviceState::FollowUp => "listening",
                DeviceState::Thinking => "thinking",
                DeviceState::Speaking => "speaking",
                DeviceState::Idle | DeviceState::Refusing | DeviceState::Ringing => "idle",
            }
        };
        if self.has_state(wanted) {
            wanted.to_string()
        } else {
            "idle".to_string()
        }
    }

    fn has_state(&self, wanted: &str) -> bool {
        self.state_names.iter().any(|name| name == wanted)
    }

    /// Shows the state the figure should be in now: asleep when the device asks for it and
    /// nothing goes on, the voice's state otherwise. The figure changes only when that changes.
    fn show_figure_state(&mut self) {
        let wanted = if self.asleep
            && self.device_state == DeviceState::Idle
            && self.has_state(ASLEEP_STATE)
        {
            ASLEEP_STATE
        } else {
            &self.voice_figure_state
        };
        if wanted != self.figure_state && self.runtime.set_state(wanted).is_ok() {
            self.figure_state = wanted.to_string();
            if self.figure_state == ASLEEP_STATE {
                self.actions.land();
            }
        }
    }

    /// Holds the asleep pose until it is called with `false`: the figure fades to it and back.
    /// It wakes by itself while the device does something, such as ringing. A figure without
    /// the asleep state keeps the pose it has.
    pub fn set_asleep(&mut self, asleep: bool) {
        self.asleep = asleep;
        self.show_figure_state();
    }

    /// The figure sleeps and has come to rest in the pose, so a few frames a second are enough.
    pub fn sleeps_soundly(&self) -> bool {
        self.figure_state == ASLEEP_STATE && self.runtime.state_seconds() >= FALL_ASLEEP_SECONDS
    }

    /// A card appeared on the screen: the eyes go to it for a moment. `right` and `up` say
    /// where the card is from the figure, as the person sees the screen: 1 is a whole screen
    /// away. A figure that sleeps does not look, nor one on a device that rings.
    pub fn look_at_card(&mut self, right: f64, up: f64) {
        if self.figure_state != ASLEEP_STATE && self.device_state != DeviceState::Ringing {
            self.gaze.look_at_card(right, up);
        }
    }

    /// The server's new voice state. The figure changes state only when the mapped state changes.
    pub fn set_voice_state(&mut self, voice_state: &VoiceState) {
        let previous = self.device_state;
        let next = voice_state.state;
        self.voice_figure_state = self.figure_state_for(voice_state);
        self.device_state = next;
        self.show_figure_state();
        if previous == next {
            return;
        }
        if matches!(next, DeviceState::Listening | DeviceState::Ringing) {
            self.gaze.leave_card();
        }
        self.gaze.look_at_person(next == DeviceState::Thinking);
        if next != DeviceState::Speaking {
            self.playback_stopped = false;
        } else {
            self.confirmed_heard_seconds = None;
            self.actions.start_answer();
        }
        if previous == DeviceState::Speaking {
            self.reply_ended(next);
        } else if previous == DeviceState::Thinking && next != DeviceState::Speaking {
            // The reply was abandoned before it was spoken: its tags do not play in the next.
            self.queue.clear();
        }
        if previous == DeviceState::Refusing {
            self.actions
                .end_scope(Scope::Refusal, EXPRESSION_OUT_SECONDS);
        }
        if next == DeviceState::Refusing {
            // A head shake and a sad face, if the figure has them.
            self.fire("shake", Scope::Refusal, 0.0);
            self.fire("sad", Scope::Refusal, 0.0);
        }
    }

    /// The state left Speaking. The person talking over the reply drops what waits and lets
    /// the actions go quickly; any other end fires the tags for after the answer.
    fn reply_ended(&mut self, next: DeviceState) {
        let queued = std::mem::take(&mut self.queue);
        let confirmed = self.confirmed_heard_seconds.take();
        self.shown_text_chars = None;
        if next == DeviceState::Listening {
            self.actions.release_all(INTERRUPT_SECONDS);
            return;
        }
        self.actions.end_scope(Scope::Reply, EXPRESSION_OUT_SECONDS);
        // A tag the device's last report confirmed as heard can be missed when the state change
        // comes before the step that brings the audio position past it. Fire those, first. A
        // tag past the confirmed position was never heard, and is dropped.
        if let (Some(heard), Some(rate)) = (confirmed, self.speech_rate)
            && rate > 0.0
        {
            let rate = f64::from(rate);
            for queued_tag in &queued {
                if let TagMoment::InClause {
                    clause_start_sample,
                    at_ms,
                    ..
                } = queued_tag.moment
                {
                    let at = clause_start_sample as f64 / rate + f64::from(at_ms) / 1000.0;
                    // Within half a sample: the sum can round just above the same moment.
                    if at <= heard + 0.5 / rate {
                        self.fire(&queued_tag.tag, Scope::Free, 0.0);
                    }
                }
            }
        }
        for queued_tag in queued {
            if matches!(
                queued_tag.moment,
                TagMoment::AfterAnswer | TagMoment::AtTextOffset { .. }
            ) {
                self.fire(&queued_tag.tag, Scope::Free, 0.0);
            }
        }
    }

    /// The device's own playback of the reply was cut before its end ("stop"). The tags not yet
    /// played are dropped, those for after the answer among them, and the reply's later tags
    /// are ignored. The server's change to idle then has nothing left to fire. When that change
    /// came first, the tags for after the answer have already started: they go out quickly. What
    /// waits by then is of the next answer, and stays. A figure in the air lands in both cases.
    pub fn speech_playback_stopped(&mut self) {
        if self.device_state != DeviceState::Speaking {
            self.actions.release_all(INTERRUPT_SECONDS);
            return;
        }
        self.queue.clear();
        self.playback_stopped = true;
        self.actions.land();
    }

    /// Time that passed without a step: the page was hidden, or its frames came late. Only a
    /// flight follows it, so that it ends in time.
    pub fn pass_missed_time(&mut self, seconds: f64) {
        self.actions.advance_flight(seconds);
    }

    /// Shows other choices on the figure as it stands. `chosen_textures` then holds a texture
    /// for every material that has a choice, also for the figure's own look.
    pub fn change_choices(
        &mut self,
        package_bytes: &[u8],
        options: &BTreeMap<String, String>,
    ) -> Result<(), FigureError> {
        let mut manifest = FigurePackage::from_zip(package_bytes)?.manifest;
        choose(&mut manifest, options);
        let paths = manifest
            .chosen_choices()
            .into_iter()
            .flat_map(|choice| choice.textures.clone())
            .collect();
        self.chosen_textures = read_textures(package_bytes, paths)?;
        self.runtime.set_choices(&manifest);
        Ok(())
    }

    /// Queues a tag. It fires at its moment, while the figure speaks.
    pub fn add_tag_event(&mut self, tag_event: TagEvent) {
        if !is_figure_tag(&tag_event.tag) || self.playback_stopped {
            return;
        }
        // Tags play only during a reply: one that comes between replies would fire in the next.
        if !matches!(
            self.device_state,
            DeviceState::Thinking | DeviceState::Speaking
        ) {
            return;
        }
        match self.tags.resolve(&tag_event.tag) {
            Some(tag) => self.queue.push(QueuedTag {
                tag: tag.name.clone(),
                moment: tag_event.moment,
            }),
            None => remember_dropped(&mut self.dropped_tags, &tag_event.tag),
        }
    }

    /// Plays a tag now. `lateness` is how long after its moment it fires, in seconds.
    fn fire(&mut self, tag_name: &str, scope: Scope, lateness: f64) {
        let Some(tag) = self.tags.resolve(tag_name) else {
            remember_dropped(&mut self.dropped_tags, tag_name);
            return;
        };
        if tag.lift.is_some() && self.figure_state == ASLEEP_STATE {
            remember_dropped(&mut self.dropped_tags, tag_name);
            return;
        }
        let late = lateness > GESTURE_LATE_SECONDS;
        if self.actions.fire(tag, scope, late, &self.gestures) == Fired::DroppedLate {
            remember_dropped(&mut self.dropped_tags, &tag.name);
        }
    }

    /// Fires the tags whose moment has come in the speech.
    fn fire_due_tags(&mut self, audio_position: Option<f64>) {
        let (Some(position), Some(rate)) = (audio_position, self.speech_rate) else {
            return;
        };
        if self.device_state != DeviceState::Speaking || rate <= 0.0 {
            return;
        }
        let rate = f64::from(rate);
        let mut due = Vec::new();
        self.queue.retain(|queued| match queued.moment {
            TagMoment::InClause {
                clause_start_sample,
                at_ms,
                ..
            } => {
                let at = clause_start_sample as f64 / rate + f64::from(at_ms) / 1000.0;
                if at <= position {
                    due.push((queued.tag.clone(), position - at));
                    false
                } else {
                    true
                }
            }
            TagMoment::AfterAnswer | TagMoment::AtTextOffset { .. } => true,
        });
        for (tag, lateness) in due {
            self.fire(&tag, Scope::Reply, lateness);
        }
    }

    /// Tells the driver how many characters of the reply text the page has shown. The tags
    /// at a text offset fire once the count reaches their offset.
    pub fn set_shown_text_chars(&mut self, shown_chars: u32) {
        self.shown_text_chars = Some(shown_chars);
        self.fire_text_tags();
    }

    /// Fires the queued tags whose text offset the page has shown.
    fn fire_text_tags(&mut self) {
        let Some(shown) = self.shown_text_chars else {
            return;
        };
        if self.device_state != DeviceState::Speaking {
            return;
        }
        let mut due = Vec::new();
        self.queue.retain(|queued| match queued.moment {
            TagMoment::AtTextOffset { text_offset_chars } if text_offset_chars <= shown => {
                due.push(queued.tag.clone());
                false
            }
            _ => true,
        });
        for tag in due {
            self.fire(&tag, Scope::Reply, 0.0);
        }
    }

    /// Sets the speech the mouth follows and the tag moments are counted in.
    pub fn set_speech(&mut self, samples: Vec<f32>, sample_rate: f32) {
        self.speech_rate = Some(sample_rate);
        self.runtime.set_speech(samples, sample_rate);
    }

    /// The sample rate the stream counts tag moments in, when it is not the rate of the samples
    /// given to `set_speech` (a browser resamples what it decodes). Call it after `set_speech`.
    pub fn set_tag_sample_rate(&mut self, sample_rate: f32) {
        self.speech_rate = Some(sample_rate);
    }

    /// The position, in seconds, the device reported as heard. Call it on each playback report.
    pub fn set_confirmed_heard_seconds(&mut self, seconds: f64) {
        self.confirmed_heard_seconds = Some(seconds);
    }

    /// The loudness (RMS) of the speech heard now, when the device plays it and the page has no
    /// samples. The mouth follows it.
    pub fn set_heard_loudness(&mut self, loudness: f64) {
        self.runtime.set_heard_loudness(loudness);
    }

    /// Stops following speech.
    pub fn clear_speech(&mut self) {
        self.speech_rate = None;
        self.runtime.clear_speech();
    }

    /// Advances `dt` seconds. `audio_position` is how far the speech has played, in seconds.
    pub fn step(&mut self, dt: f32, audio_position: Option<f64>) -> Pose {
        let seconds = f64::from(dt).max(0.0);
        self.fire_due_tags(audio_position);
        self.fire_text_tags();
        self.actions.advance(seconds);
        let mut pose = self.runtime.step(dt, audio_position);
        let driver_set = self.actions.driver_set();
        self.set_drivers
            .advance(seconds, driver_set.map(|(set, _)| set));
        self.actions
            .overlay(&mut pose, &self.gestures, self.set_drivers.time());
        self.set_drivers
            .overlay(&mut pose, driver_set.map_or(0.0, |(_, weight)| weight));
        self.gaze.advance(seconds);
        let gaze = self.gaze.value();
        let roll = self.actions.eye_roll_offset();
        pose.look_at = Some([
            (gaze[0] + roll[0]) as f32,
            (gaze[1] + roll[1]) as f32,
            (gaze[2] + roll[2]) as f32,
        ]);
        pose
    }

    /// What the driver is doing now.
    pub fn status(&self) -> DriveStatus {
        DriveStatus {
            figure_state: self.figure_state.clone(),
            expression: self.actions.expression_tag(),
            gesture: self.actions.gesture_tag(),
            queued_tags: self.queue.len(),
            dropped_tags: self.dropped_tags.clone(),
        }
    }
}
