/// The words of a text: lower case, letters and digits only, apostrophes dropped.
fn words_of(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut current = String::new();
    for character in text.chars() {
        if character.is_alphanumeric() {
            current.extend(character.to_lowercase());
        } else if character != '\'' && !current.is_empty() {
            words.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        words.push(current);
    }
    words
}

/// Whether everything in `heard` is a run of words of `reply`: the reply's own sound.
/// `heard` with no words is not.
pub(super) fn is_from_reply(heard: &str, reply: &str) -> bool {
    let heard = words_of(heard);
    if heard.is_empty() {
        return false;
    }
    words_of(reply)
        .windows(heard.len())
        .any(|window| window == heard.as_slice())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_run_of_the_replys_words_in_order_is_its_own_sound() {
        let reply = "It's half past three. The sun is out.";
        assert!(is_from_reply("half past three", reply));
        assert!(is_from_reply("Its HALF past, three!", reply));
        assert!(is_from_reply("the sun is out", reply));
        // A word of the person's own, out of order, or not next to each other.
        assert!(!is_from_reply("half past four", reply));
        assert!(!is_from_reply("three half", reply));
        assert!(!is_from_reply("half three", reply));
        assert!(!is_from_reply("stop half past three", reply));
        // Nothing heard is not the reply's sound; nothing to match is not either.
        assert!(!is_from_reply("  ... ", reply));
        assert!(!is_from_reply("half", ""));
    }
}
