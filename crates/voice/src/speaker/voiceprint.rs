//! The maths of a voiceprint and how it is stored as bytes. No model needed.

use heem_core::ports::PortError;
use heem_core::ports::speaker_match::{ScoredMatch, SpeakerMatch, Voiceprint};
use heem_protocol::ids::PersonId;

/// Make a vector length one. A vector of only zeros stays as it is.
pub fn normalise(mut vector: Vec<f32>) -> Vec<f32> {
    let length = vector.iter().map(|x| x * x).sum::<f32>().sqrt();
    if length > 0.0 {
        for x in &mut vector {
            *x /= length;
        }
    }
    vector
}

/// The mean of several embeddings, made length one. `None` for no embeddings
/// or for embeddings of different lengths.
pub fn average_and_normalise(embeddings: &[Vec<f32>]) -> Option<Vec<f32>> {
    let first = embeddings.first()?;
    if embeddings.iter().any(|e| e.len() != first.len()) {
        return None;
    }
    let mut sum = vec![0.0_f32; first.len()];
    for embedding in embeddings {
        for (total, x) in sum.iter_mut().zip(embedding) {
            *total += x;
        }
    }
    Some(normalise(sum))
}

/// The cosine similarity of two vectors: 1 for the same direction, 0 for
/// unrelated, -1 for opposite. 0 when the lengths differ or one is all zeros.
pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() {
        return 0.0;
    }
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let length_a = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let length_b = b.iter().map(|x| x * x).sum::<f32>().sqrt();
    if length_a == 0.0 || length_b == 0.0 {
        return 0.0;
    }
    dot / (length_a * length_b)
}

/// Bytes of a voiceprint: the model tag, a zero byte, then the numbers as
/// f32 little-endian. The tag ties a voiceprint to the model that made it.
pub fn encode(model_tag: &str, embedding: &[f32]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(model_tag.len() + 1 + embedding.len() * 4);
    bytes.extend_from_slice(model_tag.as_bytes());
    bytes.push(0);
    for x in embedding {
        bytes.extend_from_slice(&x.to_le_bytes());
    }
    bytes
}

/// Read the numbers back. Fails for another model's tag or a wrong length.
pub fn decode(
    model_tag: &str,
    embedding_length: usize,
    bytes: &[u8],
) -> Result<Vec<f32>, PortError> {
    let numbers = bytes
        .strip_prefix(model_tag.as_bytes())
        .and_then(|rest| rest.strip_prefix(&[0]))
        .ok_or_else(|| PortError::refused("the voiceprint is from another speaker model"))?;
    if numbers.len() != embedding_length * 4 {
        return Err(PortError::refused("the voiceprint has the wrong length"));
    }
    Ok(numbers
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect())
}

/// Whether the voiceprint is of this model, whatever its length.
pub fn is_of_model(model_tag: &str, bytes: &[u8]) -> bool {
    bytes
        .strip_prefix(model_tag.as_bytes())
        .is_some_and(|rest| rest.first() == Some(&0))
}

/// The closest voiceprint of this model, when its similarity is at least
/// `strictness`. Voiceprints of other models are skipped.
pub fn best_match(
    embedding: &[f32],
    enrolled: &[Voiceprint],
    model_tag: &str,
    strictness: f32,
) -> SpeakerMatch {
    scored_match(embedding, enrolled, model_tag, strictness).matched
}

/// The same as [`best_match`], with the similarity of every voiceprint of this model.
pub fn scored_match(
    embedding: &[f32],
    enrolled: &[Voiceprint],
    model_tag: &str,
    strictness: f32,
) -> ScoredMatch {
    let mut scores: Vec<(PersonId, f32)> = enrolled
        .iter()
        .filter_map(|voiceprint| {
            let known = decode(model_tag, embedding.len(), &voiceprint.data).ok()?;
            Some((
                voiceprint.person.clone(),
                cosine_similarity(embedding, &known),
            ))
        })
        .collect();
    scores.sort_by(|a, b| b.1.total_cmp(&a.1));
    let matched = match scores.first() {
        // Two different people with exactly the same top score: no safe answer.
        Some((leader, top))
            if *top >= strictness
                && scores
                    .iter()
                    .all(|(other, score)| score < top || other == leader) =>
        {
            SpeakerMatch::Person(leader.clone())
        }
        _ => SpeakerMatch::Unrecognised,
    };
    ScoredMatch { matched, scores }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(name: &str) -> PersonId {
        PersonId(name.into())
    }

    fn voiceprint(name: &str, embedding: &[f32]) -> Voiceprint {
        Voiceprint {
            person: person(name),
            data: encode("tag", embedding),
        }
    }

    #[test]
    fn the_average_is_length_one_and_the_cosine_tells_direction() {
        let average = average_and_normalise(&[vec![2.0, 0.0], vec![0.0, 2.0]]).unwrap();
        let length = average.iter().map(|x| x * x).sum::<f32>().sqrt();
        assert!((length - 1.0).abs() < 1e-6);
        assert!((cosine_similarity(&[1.0, 0.0], &[3.0, 0.0]) - 1.0).abs() < 1e-6);
        assert!(cosine_similarity(&[1.0, 0.0], &[0.0, 1.0]).abs() < 1e-6);
        assert!(average_and_normalise(&[]).is_none());
    }

    #[test]
    fn a_voiceprint_survives_encoding_and_a_wrong_tag_or_length_is_refused() {
        let bytes = encode("tag", &[0.5, -0.25]);
        assert_eq!(decode("tag", 2, &bytes).unwrap(), vec![0.5, -0.25]);
        assert!(decode("other", 2, &bytes).is_err());
        assert!(decode("tag", 3, &bytes).is_err());
    }

    #[test]
    fn the_closest_voiceprint_wins_only_above_the_strictness() {
        let enrolled = [
            voiceprint("ann", &[1.0, 0.0]),
            voiceprint("bob", &[0.0, 1.0]),
            Voiceprint {
                person: person("old"),
                data: encode("another-model", &[0.7, 0.7]),
            },
        ];
        let heard = [0.9, 0.1];
        assert_eq!(
            best_match(&heard, &enrolled, "tag", 0.8),
            SpeakerMatch::Person(person("ann"))
        );
        assert_eq!(
            best_match(&heard, &enrolled, "tag", 0.999),
            SpeakerMatch::Unrecognised
        );
        assert_eq!(
            best_match(&heard, &[], "tag", 0.0),
            SpeakerMatch::Unrecognised
        );
    }

    #[test]
    fn a_tie_between_different_people_is_not_recognised() {
        let tied = [
            voiceprint("ann", &[1.0, 0.0]),
            voiceprint("bob", &[1.0, 0.0]),
        ];
        assert_eq!(
            best_match(&[1.0, 0.0], &tied, "tag", 0.5),
            SpeakerMatch::Unrecognised
        );
        let same_person_twice = [
            voiceprint("ann", &[1.0, 0.0]),
            voiceprint("ann", &[1.0, 0.0]),
        ];
        assert_eq!(
            best_match(&[1.0, 0.0], &same_person_twice, "tag", 0.5),
            SpeakerMatch::Person(person("ann"))
        );
    }
}
