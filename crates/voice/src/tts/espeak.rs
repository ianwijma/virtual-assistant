//! Phonemes from espeak-ng, built from source by `build.rs` and linked in.
//!
//! espeak-ng keeps global state and is not thread safe, so every call goes
//! through one lock.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::ops::Range;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use heem_core::ports::PortError;

/// `ENOUTPUT_MODE_SYNCHRONOUS` of espeak-ng.
const OUTPUT_MODE_SYNCHRONOUS: c_int = 1;
const CHARS_UTF8: c_int = 1;
const PHONEMES_IPA: c_int = 0x02;
/// `ENS_OK` of espeak-ng.
const STATUS_OK: c_int = 0;

unsafe extern "C" {
    // The status-returning start. `espeak_Initialize` calls `exit(1)` when the
    // data is missing, which would end the whole program.
    fn espeak_ng_InitializePath(path: *const c_char);
    fn espeak_ng_Initialize(context: *mut *mut c_void) -> c_int;
    fn espeak_ng_ClearErrorContext(context: *mut *mut c_void);
    fn espeak_ng_InitializeOutput(
        output_mode: c_int,
        buffer_length: c_int,
        device: *const c_char,
    ) -> c_int;
    fn espeak_SetVoiceByName(name: *const c_char) -> c_int;
    fn espeak_TextToPhonemes(
        text: *mut *const c_void,
        text_mode: c_int,
        phoneme_mode: c_int,
    ) -> *const c_char;
}

/// Whether espeak-ng is initialised, behind the lock that guards every call.
static ESPEAK: Mutex<bool> = Mutex::new(false);

/// A word of the text and its phonemes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WordPhonemes {
    /// Where the word is in the text, in bytes.
    pub span: Range<usize>,
    /// The word's phonemes, as IPA.
    pub phonemes: String,
}

/// The phonemes of a text, as IPA. A clause end such as a comma or a full stop
/// stays in the output, as the Piper voices expect.
pub fn phonemize(text: &str, voice: &str) -> Result<String, PortError> {
    let mut guard = lock_ready()?;
    set_voice(&mut guard, voice)?;
    Ok(phonemize_locked(text))
}

/// The phonemes of each word of a text.
pub fn phonemize_words(text: &str, voice: &str) -> Result<Vec<WordPhonemes>, PortError> {
    let mut guard = lock_ready()?;
    set_voice(&mut guard, voice)?;
    let mut words = Vec::new();
    let mut start = None;
    for (index, character) in text.char_indices().chain([(text.len(), ' ')]) {
        match (start, character.is_whitespace()) {
            (None, false) => start = Some(index),
            (Some(word_start), true) => {
                let span = word_start..index;
                let phonemes = phonemize_locked(&text[span.clone()]);
                words.push(WordPhonemes { span, phonemes });
                start = None;
            }
            _ => {}
        }
    }
    Ok(words)
}

fn lock_ready() -> Result<MutexGuard<'static, bool>, PortError> {
    let mut guard = ESPEAK
        .lock()
        .map_err(|_| PortError::unavailable("espeak-ng stopped working"))?;
    if !*guard {
        let data_dir = std::env::var_os("ESPEAK_DATA_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("HEEM_ESPEAK_DATA")));
        let data_dir_text = CString::new(data_dir.to_string_lossy().as_bytes())
            .map_err(|_| PortError::unavailable("the espeak-ng data path has a NUL byte"))?;
        let mut error_context: *mut c_void = std::ptr::null_mut();
        // SAFETY: the pointer is a valid C string for the whole call, and
        // espeak-ng copies the path.
        let status = unsafe {
            espeak_ng_InitializePath(data_dir_text.as_ptr());
            let status = espeak_ng_Initialize(&mut error_context);
            espeak_ng_ClearErrorContext(&mut error_context);
            status
        };
        // SAFETY: a null device is allowed for synchronous output.
        let output_status = if status == STATUS_OK {
            unsafe { espeak_ng_InitializeOutput(OUTPUT_MODE_SYNCHRONOUS, 0, std::ptr::null()) }
        } else {
            status
        };
        if output_status != STATUS_OK {
            return Err(PortError::unavailable(format!(
                "espeak-ng cannot start with its data in {}",
                data_dir.display()
            )));
        }
        *guard = true;
    }
    Ok(guard)
}

fn set_voice(_ready: &mut MutexGuard<'_, bool>, voice: &str) -> Result<(), PortError> {
    let name = CString::new(voice)
        .map_err(|_| PortError::unavailable("the espeak-ng voice name has a NUL byte"))?;
    // SAFETY: the pointer is a valid C string for the whole call.
    if unsafe { espeak_SetVoiceByName(name.as_ptr()) } != 0 {
        return Err(PortError::unavailable(format!(
            "espeak-ng has no voice {voice}"
        )));
    }
    Ok(())
}

/// Phonemes clause by clause, with each clause's closing punctuation put back.
fn phonemize_locked(text: &str) -> String {
    let Ok(text_c) = CString::new(text) else {
        return String::new();
    };
    let base = text_c.as_ptr().cast::<c_void>();
    let mut cursor = base;
    let mut output = String::new();
    let mut consumed_before = 0usize;
    while !cursor.is_null() {
        // SAFETY: `cursor` points into `text_c`, which outlives the loop, and
        // espeak-ng moves it forward or sets it to null at the end.
        let phonemes_pointer =
            unsafe { espeak_TextToPhonemes(&mut cursor, CHARS_UTF8, PHONEMES_IPA) };
        let consumed = if cursor.is_null() {
            text.len()
        } else {
            (cursor as usize) - (base as usize)
        };
        if !phonemes_pointer.is_null() {
            // SAFETY: espeak-ng returns a NUL terminated string it owns.
            let phonemes = unsafe { CStr::from_ptr(phonemes_pointer) }.to_string_lossy();
            if !output.is_empty() {
                output.push(' ');
            }
            output.push_str(phonemes.trim());
            let clause = text.get(consumed_before..consumed).unwrap_or_default();
            if let Some(mark) = closing_mark(clause) {
                output.push(mark);
            }
        }
        consumed_before = consumed;
    }
    output
}

/// The punctuation mark that ends a clause's text. espeak-ng has already read
/// one letter of the next clause when it stops, so one letter may follow it.
fn closing_mark(clause: &str) -> Option<char> {
    let (mark_at, mark) = clause
        .char_indices()
        .rev()
        .find(|(_, character)| ",.;:!?".contains(*character))?;
    let after = &clause[mark_at + mark.len_utf8()..];
    (after.trim().chars().count() <= 1).then_some(mark)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_becomes_phonemes_with_punctuation() {
        let phonemes = phonemize("Hello, world.", "en-us").unwrap();
        assert!(phonemes.contains(','), "got: {phonemes}");
        assert!(phonemes.ends_with('.'), "got: {phonemes}");
        assert!(phonemes.contains('h'), "got: {phonemes}");

        let words = phonemize_words("Hello, world.", "en-us").unwrap();
        assert_eq!(words.len(), 2);
        assert_eq!(&"Hello, world."[words[1].span.clone()], "world.");
    }
}
