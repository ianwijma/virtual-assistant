//! `LocalSpeakerMatcher`: a CAM++ model through sherpa-onnx.

use std::path::Path;
use std::sync::Arc;

use futures::channel::oneshot;
use heem_core::ports::PortError;
use heem_core::ports::speaker_match::{ScoredMatch, SpeakerMatch, SpeakerMatcher, Voiceprint};
use heem_protocol::audio::{AudioFrame, SAMPLE_RATE};
use heem_protocol::ids::PersonId;
use sherpa_onnx::{SpeakerEmbeddingExtractor, SpeakerEmbeddingExtractorConfig};

use super::trim::without_silence_around;
use super::voiceprint::{average_and_normalise, encode, is_of_model, normalise, scored_match};
use crate::audio::{i16_to_f32, join_frames};

/// How the sound is prepared for the model: the silence around the speech is cut. A
/// voiceprint of sound that was prepared in another way does not compare, and is made again.
const PREPARATION_TAG: &str = "+speech-only";

/// Speaker matching with a local speaker embedding model.
pub struct LocalSpeakerMatcher {
    extractor: Arc<SpeakerEmbeddingExtractor>,
    /// The model file's name without its extension, and how the sound is prepared. A
    /// voiceprint belongs to what made it.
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
            model_tag: Arc::from(format!("{model_tag}{PREPARATION_TAG}")),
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

/// The length-one embedding of the speech in one clip. A clip whose speech alone is too short
/// for the model is taken whole, so no recording that was good before is refused.
fn embed(
    extractor: &SpeakerEmbeddingExtractor,
    frames: &[AudioFrame],
) -> Result<Vec<f32>, PortError> {
    let speech = without_silence_around(frames);
    embed_whole(extractor, speech).or_else(|error| {
        if speech.len() < frames.len() {
            embed_whole(extractor, frames)
        } else {
            Err(error)
        }
    })
}

fn embed_whole(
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
        let voiceprint_bytes = self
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
            data: voiceprint_bytes,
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
        let scored = self
            .identify_with_score(utterance, enrolled, strictness)
            .await?;
        Ok(scored.matched)
    }

    fn can_compare(&self, voiceprint: &Voiceprint) -> bool {
        is_of_model(&self.model_tag, &voiceprint.data)
    }

    async fn identify_with_score(
        &self,
        utterance: &[AudioFrame],
        enrolled: &[Voiceprint],
        strictness: f32,
    ) -> Result<ScoredMatch, PortError> {
        let utterance = utterance.to_vec();
        let enrolled = enrolled.to_vec();
        let model_tag = Arc::clone(&self.model_tag);
        self.off_runtime(move |extractor| {
            let embedding = embed(extractor, &utterance)?;
            Ok(scored_match(&embedding, &enrolled, &model_tag, strictness))
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use futures::executor::block_on;

    use super::*;
    use crate::audio::to_frames;
    use crate::speaker::voiceprint::{cosine_similarity, decode};
    use crate::test_support::models_dir;

    const MODEL_FILE: &str = "3dspeaker_speech_campplus_sv_zh_en_16k-common_advanced.onnx";
    /// The approved default strictness (`DEFAULT_STRICTNESS` in the server's
    /// enrolment module, which this crate cannot reach). Own voices scored
    /// 0.63 and up, strangers 0.49 and below.
    const STRICTNESS: f32 = 0.6;
    const RATE: usize = SAMPLE_RATE as usize;

    /// Sorted names of the entries of a folder.
    fn sorted_names(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    /// The utterances of one chapter, as 16 kHz mono samples, in file order.
    fn chapter(root: &Path, speaker: &str, chapter: &str) -> Vec<Vec<i16>> {
        let folder = root.join(speaker).join(chapter);
        sorted_names(&folder)
            .into_iter()
            .filter(|name| name.ends_with(".flac"))
            .map(|name| {
                let path: PathBuf = folder.join(name);
                let mut reader = claxon::FlacReader::open(&path).unwrap();
                assert_eq!(reader.streaminfo().sample_rate, SAMPLE_RATE);
                assert_eq!(reader.streaminfo().bits_per_sample, 16);
                reader
                    .samples()
                    .map(|sample| sample.unwrap() as i16)
                    .collect()
            })
            .collect()
    }

    fn clip(samples: &[i16]) -> Vec<AudioFrame> {
        to_frames(samples)
    }

    /// A wake-word-like clip: about 1 s of speech after 0.3 s of silence.
    fn wake_clip(utterance: &[i16]) -> Option<Vec<AudioFrame>> {
        let from = RATE * 3 / 10;
        (utterance.len() >= from + RATE).then(|| clip(&utterance[from..from + RATE]))
    }

    /// A whole utterance, cut to at most `seconds`.
    fn cut(utterance: &[i16], seconds: usize) -> Vec<AudioFrame> {
        clip(&utterance[..utterance.len().min(RATE * seconds)])
    }

    fn percentile(sorted: &[f32], share: f64) -> f32 {
        let index = ((sorted.len() as f64 * share).ceil() as usize).clamp(1, sorted.len()) - 1;
        sorted[index]
    }

    #[test]
    #[ignore = "needs models: see crates/voice/src/speaker/README.md"]
    fn members_are_told_apart_and_a_guest_is_not_recognised() {
        let matcher = LocalSpeakerMatcher::new(&models_dir().join(MODEL_FILE)).unwrap();
        let tag = &matcher.model_tag;
        let root = models_dir().join("LibriSpeech/dev-clean-2");

        let speakers = sorted_names(&root);
        let (multi, single): (Vec<_>, Vec<_>) = speakers
            .into_iter()
            .partition(|speaker| sorted_names(&root.join(speaker)).len() >= 2);
        let members: Vec<String> = multi.iter().take(4).cloned().collect();
        let guests: Vec<String> = multi
            .iter()
            .skip(4)
            .chain(&single)
            .cloned()
            .collect::<Vec<_>>();
        let mut guests = guests;
        guests.sort();
        guests.truncate(4);
        assert_eq!((members.len(), guests.len()), (4, 4));

        // Enrol each member from the first chapter, test from the second.
        let mut voiceprints = Vec::new();
        let mut member_tests: Vec<(String, Vec<Vec<AudioFrame>>)> = Vec::new();
        for member in &members {
            let chapters = sorted_names(&root.join(member));
            let first = chapter(&root, member, &chapters[0]);
            let mut recordings: Vec<Vec<AudioFrame>> =
                first.iter().filter_map(|u| wake_clip(u)).take(5).collect();
            recordings.extend(first.iter().skip(5).take(5).map(|u| cut(u, 4)));
            assert!(recordings.len() >= 8, "{member}: too few enrolment clips");
            let voiceprint =
                block_on(matcher.enrol(&PersonId(member.clone()), recordings)).unwrap();
            voiceprints.push(voiceprint);

            let second = chapter(&root, member, &chapters[1]);
            member_tests.push((
                member.clone(),
                second.iter().take(5).map(|u| cut(u, 3)).collect(),
            ));
        }
        let known: Vec<Vec<f32>> = voiceprints
            .iter()
            .map(|v| decode(tag, 192, &v.data).unwrap())
            .collect();

        let mut guest_tests: Vec<(String, Vec<Vec<AudioFrame>>)> = Vec::new();
        for guest in &guests {
            let chapters = sorted_names(&root.join(guest));
            let utterances = chapter(&root, guest, &chapters[0]);
            guest_tests.push((
                guest.clone(),
                utterances.iter().take(3).map(|u| cut(u, 3)).collect(),
            ));
        }

        let mut impostor_scores: Vec<f32> = Vec::new();
        let mut own_scores: Vec<f32> = Vec::new();
        eprintln!("rows: heard speaker; columns: members {members:?}");
        for (speaker, clips) in member_tests.iter().chain(&guest_tests) {
            let is_member = members.contains(speaker);
            let mut recognised = 0;
            for heard in clips {
                let embedding = embed(&matcher.extractor, heard).unwrap();
                let scores: Vec<f32> = known
                    .iter()
                    .map(|voiceprint| cosine_similarity(&embedding, voiceprint))
                    .collect();
                eprintln!(
                    "{}{speaker}: {scores:.3?}",
                    if is_member { "member " } else { "guest  " }
                );
                for (member, score) in members.iter().zip(&scores) {
                    if member == speaker {
                        own_scores.push(*score);
                    } else {
                        impostor_scores.push(*score);
                    }
                }
                let matched = block_on(matcher.identify(heard, &voiceprints, STRICTNESS)).unwrap();
                if is_member {
                    match &matched {
                        SpeakerMatch::Person(person) if person.0 == *speaker => recognised += 1,
                        SpeakerMatch::Person(person) => {
                            panic!("member {speaker} was taken for {}", person.0)
                        }
                        SpeakerMatch::Unrecognised => {}
                    }
                } else {
                    assert_eq!(matched, SpeakerMatch::Unrecognised, "guest {speaker}");
                }
            }
            if is_member {
                eprintln!(
                    "member {speaker}: {recognised} of {} recognised",
                    clips.len()
                );
                assert!(recognised >= 3, "member {speaker}: {recognised} recognised");
            }
        }

        impostor_scores.sort_by(f32::total_cmp);
        let at_one_in_a_thousand = percentile(&impostor_scores, 0.999);
        let own_passing = own_scores
            .iter()
            .filter(|score| **score >= at_one_in_a_thousand)
            .count();
        eprintln!(
            "impostor comparisons: {}, max {:.3}, 99.9th percentile {:.3}",
            impostor_scores.len(),
            impostor_scores.last().unwrap(),
            at_one_in_a_thousand
        );
        eprintln!("impostor scores: {impostor_scores:.3?}");
        eprintln!(
            "own-voice clips passing {:.3}: {} of {} ({:.0}%)",
            at_one_in_a_thousand,
            own_passing,
            own_scores.len(),
            100.0 * own_passing as f64 / own_scores.len() as f64
        );
    }
}
