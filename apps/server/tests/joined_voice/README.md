# Joined voice path: the recordings

The joined voice test (`apps/client/src-tauri/src/voice/joined_tests.rs`)
plays recorded human speech in place of the microphone. This folder holds
the text only: this README and `manifest.example.json`.

**Recordings never enter the repository** (decision 1136: the repository is
public). Do not commit audio, and do not add it to CI. The test is
`#[ignore]` and is run by hand. If a model, a recording or a manifest entry
is missing, the test panics with a message.

## Folder layout

The recordings live outside the repository. The environment variable
`HEEM_VOICE_RECORDINGS` points to the folder, next to `HEEM_VOICE_MODELS`.

```
$HEEM_VOICE_RECORDINGS/
  manifest.json
  wake.wav  request1.wav  request2.wav  stop.wav
  ew1.wav ... ew5.wav        enrolment, wake word
  es0.wav ... es4.wav        enrolment, sentences
  ow1.wav ... ow5.wav        other person, wake word
  os0.wav ... os4.wav        other person, sentences
```

`manifest.example.json` shows the shape. Paths in the manifest are relative
to the manifest's folder. Each `expect` list holds 1 to 3 lowercase words
that the speech recogniser (Moonshine tiny) must hear in that clip.

## Format

Every clip is 16 kHz, mono, signed 16-bit WAV. Convert with:

```
ffmpeg -i in.flac -ar 16000 -ac 1 -sample_fmt s16 out.wav
```

## What each clip says: the owner's own set

| Clip | What the person says |
|---|---|
| `wake` | The wake word alone. `wake_phrase` in the manifest is that word. |
| `request_timer_list` | "Set a timer for forty seconds and add milk to the shopping list." |
| `request_long` | A question with a long answer. |
| `stop` | "Stop." Trim the silence, but keep about 150 ms before the word: the 's' is quiet. Make it clear and loud. |
| `enrol_wake` | The wake word, five times. |
| `enrol_sentences` | The five sentences of `apps/server/src/enrolment/mod.rs:40-44`, in order (ids 0 to 4). |
| `other_speaker_enrol_wake` | A second person says the wake word, five times. |
| `other_speaker_enrol_sentences` | The same second person reads the five sentences. |

The second person is the negative control: the turn must not be attributed
to the first person.

## The public stand-in set

Used until the owner records their own. The speakers do not say the wake
word or the enrolment sentences, so the speaker match is a stand-in. The
sex of speakers 1272 and 1462 is unknown here (`SPEAKERS.TXT` is not on the
machine). Manifest `set` is `public-standin`; `wake_phrase` is "one minute".

Sources:

- LibriSpeech `dev-clean-2`, the mini set from
  <https://www.openslr.org/31>. Licence CC BY 4.0. Attribution: V. Panayotov,
  G. Chen, D. Povey, S. Khudanpur, "LibriSpeech: an ASR corpus based on
  public domain audio books", ICASSP 2015.
- Google Speech Commands v2 test set, from
  <https://storage.googleapis.com/download.tensorflow.org/data/speech_commands_test_set_v0.02.tar.gz>
  (md5 `854c580ee90bff80c516491c84544e32`). Licence CC BY 4.0. Attribution:
  P. Warden, "Speech Commands: A Dataset for Limited-Vocabulary Speech
  Recognition", 2018.

Clips (LibriSpeech ids are `speaker-chapter-utterance`; all of speaker A are
in chapter 141231, all of speaker B in chapter 170142):

| Clip | Source | Moonshine hears |
|---|---|---|
| `wake.wav` | 1272-141231-0004, first 1.4 s only | "One minute." |
| `request1.wav` | 1272-141231-0003 | "His instant panic was followed by a small, sharp blow high on his chest." |
| `request2.wav` | 1272-141231-0027 | "When the buzzer sounded, he pulled his foil from his second startled grasp and ran forward." |
| `stop.wav` | Speech Commands `stop/3b4f8f24_nohash_0.wav`, silence trimmed to 150 ms before the first sample above 1000, peak scaled to about 20000 | "Stop." |
| `ew1` to `ew5` | 1272-141231-0005, -0006, -0007, -0008, -0011 | not checked |
| `es0` to `es4` | 1272-141231-0009, -0012, -0014, -0019, -0021 | not checked |
| `ow1` to `ow5` | 1462-170142-0000, -0002, -0004, -0006, -0008 | not checked |
| `os0` to `os4` | 1462-170142-0009, -0010, -0012, -0013, -0016 | not checked |

Speaker A is LibriSpeech 1272. Speaker B (the negative control) is 1462.
The Speech Commands speaker hash is `3b4f8f24`.

## Run it

In `apps/client/src-tauri`:

```
HEEM_VOICE_MODELS=/workspace/build-cache/ian/heem-voice-models HEEM_VOICE_RECORDINGS=/workspace/build-cache/ian/heem-voice-recordings cargo test joined -- --ignored --nocapture --test-threads=1
```

Optional: `HEEM_JOINED_EVENTS_OUT=/path/events.json` makes step 6 write the
messages the server sent the desktop (`voice.state`, `character.tag`, with
their times) as JSON in the format of the figure view's test page
(`packages/figure-view/src/drive/recordings/listen-think-speak.json`). The
page can then replay a real run.

Step 6 runs on the default butterfly package, as the desktop's core holds it.
If the core does not hold it in time, step 6 fails: there is no stand-in.

Step 7 is one throw of the recorded "stop" over the long reply, with no
retry. If "stop" is not heard, the later steps still run, and the test then
fails at the end with a message that only step 7 missed and what was heard
instead. Decision 1781 accepts about 58 % per try, so run the test again.
If "stop" is heard, the server must
leave Speaking, the device must report the stop and nothing may play after it:
those stay hard failures.
