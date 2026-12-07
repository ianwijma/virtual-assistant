//! `LocalSpeakerMatcher`: a CAM++ model through sherpa-onnx.

use std::path::Path;
use std::sync::Arc;

use futures::channel::oneshot;
use heem_core::ports::PortError;
use heem_core::ports::speaker_match::{SpeakerMatch, SpeakerMatcher, Voiceprint};
use heem_protocol::audio::{AudioFrame, SAMPLE_RATE};
use heem_protocol::ids::PersonId;
use sherpa_onnx::{SpeakerEmbeddingExtractor, SpeakerEmbeddingExtractorConfig};

use super::voiceprint::{average_and_normalise, best_match, encode, normalise};
use crate::audio::{i16_to_f32, join_frames};

/// Speaker matching with a local speaker embedding model.
pub struct LocalSpeakerMatcher {
    extractor: Arc<SpeakerEmbeddingExtractor>,
    /// The model file's name without its extension. A voiceprint belongs to
    /// the model that made it.
    model_tag: Arc<str>,
}

impl LocalSpeakerMatcher {
    /// Load the speaker model file.
    pub fn new(model: &Path) -> Result<Self, PortError> {
        let model_tag = model
            .file_stem()
            .and_then(|stem| stem.to_str())
            .ok_or_else(|| PortError::not_found(format!("no model file at {}", model.display())))?;
        if !model.is_file() {
            return Err(PortError::not_found(format!(
                "no speaker model at {}",
                model.display()
            )));
        }
        let config = SpeakerEmbeddingExtractorConfig {
            model: Some(model.to_string_lossy().into_owned()),
            num_threads: 2,
            ..Default::default()
        };
        let extractor = SpeakerEmbeddingExtractor::create(&config).ok_or_else(|| {
            PortError::unavailable(format!("cannot load the speaker model {}", model.display()))
        })?;
        Ok(Self {
            extractor: Arc::new(extractor),
            model_tag: Arc::from(model_tag),
        })
    }

    /// Run blocking work on a thread of its own, so the async runtime is free.
    async fn off_runtime<T: Send + 'static>(
        &self,
        work: impl FnOnce(&SpeakerEmbeddingExtractor) -> Result<T, PortError> + Send + 'static,
    ) -> Result<T, PortError> {
        let extractor = Arc::clone(&self.extractor);
        let (done_tx, done_rx) = oneshot::channel();
        std::thread::spawn(move || {
            let _ = done_tx.send(work(&extractor));
        });
        done_rx
            .await
            .map_err(|_| PortError::other("the speaker matching stopped"))?
    }
}

/// The length-one embedding of one clip.
fn embed(
    extractor: &SpeakerEmbeddingExtractor,
    frames: &[AudioFrame],
) -> Result<Vec<f32>, PortError> {
    let samples = i16_to_f32(&join_frames(frames));
    let stream = extractor
        .create_stream()
        .ok_or_else(|| PortError::unavailable("cannot start a speaker stream"))?;
    stream.accept_waveform(SAMPLE_RATE as i32, &samples);
    stream.input_finished();
    if !extractor.is_ready(&stream) {
        return Err(PortError::refused(
            "the recording is too short to hear a voice",
        ));
    }
    extractor
        .compute(&stream)
        .map(normalise)
        .ok_or_else(|| PortError::other("the speaker model gave no result"))
}

#[async_trait::async_trait]
impl SpeakerMatcher for LocalSpeakerMatcher {
    async fn enrol(
        &self,
        person: &PersonId,
        recordings: Vec<Vec<AudioFrame>>,
    ) -> Result<Voiceprint, PortError> {
        if recordings.is_empty() {
            return Err(PortError::refused(
                "no recordings to make a voiceprint from",
            ));
        }
        let model_tag = Arc::clone(&self.model_tag);
        let data = self
            .off_runtime(move |extractor| {
                let embeddings = recordings
                    .iter()
                    .map(|recording| embed(extractor, recording))
                    .collect::<Result<Vec<_>, _>>()?;
                let average = average_and_normalise(&embeddings)
                    .ok_or_else(|| PortError::other("the embeddings do not fit together"))?;
                Ok(encode(&model_tag, &average))
            })
            .await?;
        Ok(Voiceprint {
            person: person.clone(),
            data,
        })
    }

    /// `strictness` is the lowest cosine similarity accepted: higher is
    /// stricter. There is no default.
    async fn identify(
        &self,
        utterance: &[AudioFrame],
        enrolled: &[Voiceprint],
        strictness: f32,
    ) -> Result<SpeakerMatch, PortError> {
        let utterance = utterance.to_vec();
        let enrolled = enrolled.to_vec();
        let model_tag = Arc::clone(&self.model_tag);
        self.off_runtime(move |extractor| {
            let embedding = embed(extractor, &utterance)?;
            Ok(best_match(&embedding, &enrolled, &model_tag, strictness))
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use futures::executor::block_on;

    use super::*;
    use crate::audio::{f32_to_i16, resample, to_frames};
    use crate::speaker::voiceprint::{cosine_similarity, decode};
    use crate::test_support::models_dir;
    use crate::tts::KokoroVoice;

    const MODEL_FILE: &str = "3dspeaker_speech_campplus_sv_zh_en_16k-common_advanced.onnx";
    const STRICTNESS: f32 = 0.5;

    const ENROLMENT_SENTENCES: [&str; 5] = [
        "The weather is mild today and the streets are quiet.",
        "Please remind me to buy bread and milk on the way home.",
        "A small boat crossed the lake before the sun went down.",
        "She opened the window and listened to the rain on the roof.",
        "Tomorrow we will walk along the river and then have lunch.",
    ];
    const TEST_SENTENCES: [&str; 2] = [
        "The library closes early on Sundays, so we should leave soon.",
        "He packed a bag with books, a blanket and a bottle of water.",
    ];

    fn clips(voice: &str, sentences: &[&str]) -> Vec<Vec<AudioFrame>> {
        let voice = KokoroVoice::load(&models_dir().join("kokoro-en-v0_19"), voice).unwrap();
        sentences
            .iter()
            .map(|text| {
                let spoken = voice.speak(text).unwrap();
                let samples = resample(&spoken.samples, spoken.sample_rate, SAMPLE_RATE);
                to_frames(&f32_to_i16(&samples))
            })
            .collect()
    }

    #[test]
    #[ignore = "needs models: see crates/voice/README.md"]
    fn members_are_told_apart_and_a_guest_is_not_recognised() {
        let matcher = LocalSpeakerMatcher::new(&models_dir().join(MODEL_FILE)).unwrap();
        // American voices only: the British ones need an espeak-ng voice
        // that is not installed here.
        let members = ["am_adam", "af_bella", "am_michael"];
        let guest = "af_nicole";

        let mut voiceprints = Vec::new();
        for member in members {
            let person = PersonId(member.into());
            let voiceprint =
                block_on(matcher.enrol(&person, clips(member, &ENROLMENT_SENTENCES))).unwrap();
            voiceprints.push(voiceprint);
        }
        let embeddings: Vec<Vec<f32>> = voiceprints
            .iter()
            .map(|v| {
                decode(
                    "3dspeaker_speech_campplus_sv_zh_en_16k-common_advanced",
                    192,
                    &v.data,
                )
                .unwrap()
            })
            .collect();

        let mut heard: Vec<(&str, Vec<AudioFrame>)> = Vec::new();
        for voice in members.into_iter().chain([guest]) {
            for clip in clips(voice, &TEST_SENTENCES) {
                heard.push((voice, clip));
            }
        }
        for (voice, clip) in &heard {
            let embedding = embed(&matcher.extractor, clip).unwrap();
            let similarities: Vec<f32> = embeddings
                .iter()
                .map(|known| cosine_similarity(&embedding, known))
                .collect();
            eprintln!("{voice}: similarity to {members:?} = {similarities:.3?}");

            let matched = block_on(matcher.identify(clip, &voiceprints, STRICTNESS)).unwrap();
            if *voice == guest {
                assert_eq!(matched, SpeakerMatch::Unrecognised, "{voice}");
            } else {
                assert_eq!(matched, SpeakerMatch::Person(PersonId((*voice).into())));
            }
        }
    }
}
