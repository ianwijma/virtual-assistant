//! The browser API of the figure: what `@heem/figure-view` calls.

use wasm_bindgen::prelude::*;

use crate::error::FigureError;
use crate::package::{self, FigurePackage};
use crate::runtime::FigureRuntime;

fn to_js(error: FigureError) -> JsError {
    JsError::new(&error.to_string())
}

/// The still picture in a package for these choices, `undefined` when it holds none.
/// `choices_json` is option name to choice name; an unknown or missing choice falls back to
/// the first.
#[wasm_bindgen(js_name = stillPicture)]
pub fn still_picture(package_bytes: &[u8], choices_json: &str) -> Result<Option<Vec<u8>>, JsError> {
    let choices =
        serde_json::from_str(choices_json).map_err(|error| JsError::new(&error.to_string()))?;
    package::still_picture(package_bytes, &choices).map_err(to_js)
}

/// One running figure.
#[wasm_bindgen(js_name = FigureHandle)]
pub struct FigureHandle {
    model: Vec<u8>,
    runtime: FigureRuntime,
}

#[wasm_bindgen(js_class = FigureHandle)]
impl FigureHandle {
    /// Opens a package. Throws an `Error` with a readable message when the package is bad.
    #[wasm_bindgen(constructor)]
    pub fn new(package_bytes: &[u8], seed: f64) -> Result<FigureHandle, JsError> {
        let package = FigurePackage::from_zip(package_bytes).map_err(to_js)?;
        let model = package.model.clone();
        let runtime = FigureRuntime::new(package, seed as u64).map_err(to_js)?;
        Ok(FigureHandle { model, runtime })
    }

    /// The bytes of the `.vrm` model.
    #[wasm_bindgen(js_name = modelBytes)]
    pub fn model_bytes(&self) -> Vec<u8> {
        self.model.clone()
    }

    /// The names of the states the figure has.
    #[wasm_bindgen(js_name = stateNames)]
    pub fn state_names(&self) -> Vec<String> {
        self.runtime.state_names()
    }

    /// The names of the optional meshes to hide: those the chosen choices do not show.
    #[wasm_bindgen(js_name = hiddenParts)]
    pub fn hidden_parts(&self) -> Vec<String> {
        self.runtime.hidden_parts()
    }

    /// Changes state. Throws on an unknown name.
    #[wasm_bindgen(js_name = setState)]
    pub fn set_state(&mut self, name: &str) -> Result<(), JsError> {
        self.runtime.set_state(name).map_err(to_js)
    }

    /// Sets the speech the mouth follows: mono samples.
    #[wasm_bindgen(js_name = setSpeech)]
    pub fn set_speech(&mut self, samples: Vec<f32>, sample_rate: f32) {
        self.runtime.set_speech(samples, sample_rate);
    }

    /// Stops following speech.
    #[wasm_bindgen(js_name = clearSpeech)]
    pub fn clear_speech(&mut self) {
        self.runtime.clear_speech();
    }

    /// Advances `dt` seconds. `audio_position` is in seconds; below 0 means no sound is playing.
    /// Returns the pose as JSON.
    pub fn step(&mut self, dt: f32, audio_position: f64) -> Result<String, JsError> {
        let position = (audio_position >= 0.0).then_some(audio_position);
        let pose = self.runtime.step(dt, position);
        serde_json::to_string(&pose).map_err(|error| JsError::new(&error.to_string()))
    }
}
