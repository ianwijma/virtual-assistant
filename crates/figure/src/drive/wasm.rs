//! The browser API of the driven figure: what `@heem/figure-view` calls.

use heem_protocol::character::TagEvent;
use heem_protocol::voice::VoiceState;
use wasm_bindgen::prelude::*;

use super::{FigureDriver, FigureReference};
use crate::error::FigureError;

fn to_js(error: FigureError) -> JsError {
    JsError::new(&error.to_string())
}

fn json_error(error: serde_json::Error) -> JsError {
    JsError::new(&error.to_string())
}

/// One figure driven by the server.
#[wasm_bindgen(js_name = DriveHandle)]
pub struct DriveHandle {
    driver: FigureDriver,
}

#[wasm_bindgen(js_class = DriveHandle)]
impl DriveHandle {
    /// Opens a package. Throws an `Error` with a readable message when the package is bad.
    #[wasm_bindgen(constructor)]
    pub fn new(package_bytes: &[u8], seed: f64) -> Result<DriveHandle, JsError> {
        let driver = FigureDriver::from_zip(package_bytes, seed as u64).map_err(to_js)?;
        Ok(DriveHandle { driver })
    }

    /// Opens the package of an assistant's figure. `figure_json` is the figure reference of
    /// the assistant's character record. Throws when the package is another figure.
    #[wasm_bindgen(js_name = forCharacter)]
    pub fn for_character(
        package_bytes: &[u8],
        figure_json: &str,
        seed: f64,
    ) -> Result<DriveHandle, JsError> {
        let figure: FigureReference = serde_json::from_str(figure_json).map_err(json_error)?;
        let driver =
            FigureDriver::for_character(package_bytes, &figure, seed as u64).map_err(to_js)?;
        Ok(DriveHandle { driver })
    }

    /// Sets the parts of the figure the device shows, such as `arms`.
    #[wasm_bindgen(js_name = setShownParts)]
    pub fn set_shown_parts(&mut self, parts: Vec<String>) {
        self.driver.set_shown_parts(parts);
    }

    /// The bytes of the `.vrm` model.
    #[wasm_bindgen(js_name = modelBytes)]
    pub fn model_bytes(&self) -> Vec<u8> {
        self.driver.model_bytes().to_vec()
    }

    /// The names of the optional meshes to hide: those the chosen choices do not show.
    #[wasm_bindgen(js_name = hiddenParts)]
    pub fn hidden_parts(&self) -> Vec<String> {
        self.driver.hidden_parts()
    }

    /// The materials the chosen colours give another texture.
    #[wasm_bindgen(js_name = texturedMaterials)]
    pub fn textured_materials(&self) -> Vec<String> {
        self.driver.chosen_textures().keys().cloned().collect()
    }

    /// The PNG the chosen colours give a material, empty when they give it none.
    #[wasm_bindgen(js_name = textureBytes)]
    pub fn texture_bytes(&self, material: &str) -> Vec<u8> {
        self.driver
            .chosen_textures()
            .get(material)
            .cloned()
            .unwrap_or_default()
    }

    /// Shows other choices on the figure as it stands. `options_json` is option name to choice
    /// name. The hidden parts and the textures are then those of the new choices.
    #[wasm_bindgen(js_name = changeChoices)]
    pub fn change_choices(
        &mut self,
        package_bytes: &[u8],
        options_json: &str,
    ) -> Result<(), JsError> {
        let options = serde_json::from_str(options_json).map_err(json_error)?;
        self.driver
            .change_choices(package_bytes, &options)
            .map_err(to_js)
    }

    /// Seconds that passed without a step, for a flight: it ends in time.
    #[wasm_bindgen(js_name = passMissedTime)]
    pub fn pass_missed_time(&mut self, seconds: f64) {
        self.driver.pass_missed_time(seconds);
    }

    /// The names of the states the figure has.
    #[wasm_bindgen(js_name = stateNames)]
    pub fn state_names(&self) -> Vec<String> {
        self.driver.state_names()
    }

    /// The server's voice state, as JSON. Throws when the JSON is not a voice state.
    #[wasm_bindgen(js_name = setVoiceState)]
    pub fn set_voice_state(&mut self, json: &str) -> Result<(), JsError> {
        let voice_state: VoiceState = serde_json::from_str(json).map_err(json_error)?;
        self.driver.set_voice_state(&voice_state);
        Ok(())
    }

    /// Holds the asleep pose while nothing goes on, until it is called with `false`.
    #[wasm_bindgen(js_name = setAsleep)]
    pub fn set_asleep(&mut self, asleep: bool) {
        self.driver.set_asleep(asleep);
    }

    /// A card appeared: the figure looks at it for a moment. `right` and `up` say where it is
    /// from the figure, as the person sees the screen; 1 is a whole screen away.
    #[wasm_bindgen(js_name = lookAtCard)]
    pub fn look_at_card(&mut self, right: f64, up: f64) {
        self.driver.look_at_card(right, up);
    }

    /// Whether the figure sleeps and has come to rest, so a few frames a second are enough.
    #[wasm_bindgen(js_name = sleepsSoundly)]
    pub fn sleeps_soundly(&self) -> bool {
        self.driver.sleeps_soundly()
    }

    /// A tag event of the reply, as JSON. Throws when the JSON is not a tag event.
    #[wasm_bindgen(js_name = addTagEvent)]
    pub fn add_tag_event(&mut self, json: &str) -> Result<(), JsError> {
        let tag_event: TagEvent = serde_json::from_str(json).map_err(json_error)?;
        self.driver.add_tag_event(tag_event);
        Ok(())
    }

    /// Sets the speech the mouth follows: mono samples.
    #[wasm_bindgen(js_name = setSpeech)]
    pub fn set_speech(&mut self, samples: Vec<f32>, sample_rate: f32) {
        self.driver.set_speech(samples, sample_rate);
    }

    /// The loudness (RMS, 0 to 1) of the speech heard now, when the device plays it and the
    /// page has no samples. The mouth follows it; 0 closes it.
    #[wasm_bindgen(js_name = setHeardLoudness)]
    pub fn set_heard_loudness(&mut self, loudness: f64) {
        self.driver.set_heard_loudness(loudness);
    }

    /// The sample rate of the stream the tag moments are counted in. Call it after `setSpeech`
    /// when the samples were resampled.
    #[wasm_bindgen(js_name = setTagSampleRate)]
    pub fn set_tag_sample_rate(&mut self, sample_rate: f32) {
        self.driver.set_tag_sample_rate(sample_rate);
    }

    /// The position, in seconds, the device reported as heard. Call it on each playback report.
    #[wasm_bindgen(js_name = setConfirmedHeardSeconds)]
    pub fn set_confirmed_heard_seconds(&mut self, seconds: f64) {
        self.driver.set_confirmed_heard_seconds(seconds);
    }

    /// How many characters of the reply text the page has shown. The tags at a text offset
    /// fire when it reaches their offset.
    #[wasm_bindgen(js_name = setShownTextChars)]
    pub fn set_shown_text_chars(&mut self, shown_chars: u32) {
        self.driver.set_shown_text_chars(shown_chars);
    }

    /// The device cut its playback of the reply short: the tags not yet played are dropped.
    #[wasm_bindgen(js_name = speechPlaybackStopped)]
    pub fn speech_playback_stopped(&mut self) {
        self.driver.speech_playback_stopped();
    }

    /// Stops following speech.
    #[wasm_bindgen(js_name = clearSpeech)]
    pub fn clear_speech(&mut self) {
        self.driver.clear_speech();
    }

    /// Advances `dt` seconds. `audio_position` is in seconds; below 0 means no sound is playing.
    /// Returns the pose as JSON.
    pub fn step(&mut self, dt: f32, audio_position: f64) -> Result<String, JsError> {
        let position = (audio_position >= 0.0).then_some(audio_position);
        let pose = self.driver.step(dt, position);
        serde_json::to_string(&pose).map_err(json_error)
    }

    /// What the driver is doing, as JSON.
    pub fn status(&self) -> Result<String, JsError> {
        serde_json::to_string(&self.driver.status()).map_err(json_error)
    }
}
