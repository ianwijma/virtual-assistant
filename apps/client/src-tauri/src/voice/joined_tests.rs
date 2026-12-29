//! The joined voice path: a person's recorded voice in place of the
//! microphone, a fake room in place of the speaker, and everything between
//! them real. The desktop is the app's own core with its voice and the
//! server is the real one in this process. The speech engines are the real
//! ones (Moonshine, Silero, Piper and the CAM++ speaker model). Only the AI
//! provider is scripted, so no paid call is made.
//!
//! The tests are ignored: they need the models and the recordings, which are
//! never in the repository. See `apps/server/tests/joined_voice/README.md`.
//!
//! The desk is a household device in a room, approved by the person's own
//! desktop. A personal device takes the person who signed in as the speaker
//! of every turn, so only a household device can show that the voice was
//! recognised, or was not.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use heem_core::notifications::schedule::FixedOffsetCalendar;
use heem_core::ports::ai::{AiEvent, StopReason, ToolCall};
use heem_core::ports::event_log::EventLog;
use heem_core::ports::lists::Lists;
use heem_core::ports::storage::ReadPositionStore;
use heem_core::sync::SyncClient;
use heem_core::timers::device::DeviceTimerStore;
use heem_figure::drive::FigureDriver;
use heem_protocol::Message;
use heem_protocol::audio::{AudioFrame, FRAME_SAMPLES, SPEECH_SAMPLE_RATE};
use heem_protocol::character::TagEvent;
use heem_protocol::device_copy::{DeviceFigurePackage, DeviceFigurePackageRead, DeviceLists};
use heem_protocol::enrolment::{Done, EnrolmentRecording, EnrolmentRefused, RecordingKind, Submit};
use heem_protocol::ids::{ListId, PersonId, Seq, Timestamp};
use heem_protocol::sync::LogEvent;
use heem_protocol::voice::{DeviceState, VoiceState};
use heem_voice::audio::{f32_to_i16, i16_to_f32, read_wav, resample};
use serde::Deserialize;
use serde_json::{Value, json};

use super::tests::{
    Desk, ONE_SECOND, PersonDesktop, RealModels, ServerEvent, now_ms, trimmed_and_scaled, wait_for,
};
use crate::discovery::joined::Ui;
use crate::storage::DeviceStore;
use crate::timers::{DesktopTimers, RingSink, Ringing};

/// The folder with the recordings and their `manifest.json`.
const RECORDINGS_ENV: &str = "HEEM_VOICE_RECORDINGS";

/// How long the timer the person asks for counts down. It is long enough for
/// the ring to come after the "stop" step, which the test checks.
/// (A missed "stop" waits up to HEARD_WAIT, so it is long.)
const TIMER_SECONDS: u64 = 120;

/// How long after its due time the desktop may take to ring the timer.
const RING_MARGIN: Duration = Duration::from_secs(30);

/// How often the desktop's timers are stepped here (the app steps every second).
const RING_STEP: Duration = Duration::from_millis(200);

/// The waits of the steps. Each is the most the step may take, not a pause.
const WAKE_WAIT: Duration = Duration::from_secs(30);
const HEARD_WAIT: Duration = Duration::from_secs(30);
const SPEAKER_WAIT: Duration = Duration::from_secs(30);
const SERVER_WAIT: Duration = Duration::from_secs(30);
const REPLY_WAIT: Duration = Duration::from_secs(60);
const ENROL_WAIT: Duration = Duration::from_secs(120);
const STOP_WAIT: Duration = Duration::from_secs(10);
const SECOND_DEVICE_WAIT: Duration = Duration::from_secs(30);
const FIGURE_PACKAGE_WAIT: Duration = Duration::from_secs(15);

/// The shipped figure of the assistant (the server's default, decision 1472),
/// and the tag its first reply carries (the butterfly's package has it).
const FIGURE: &str = "butterfly";
const FIGURE_TAG: &str = "smile";

/// The list the person's request names. The server makes it itself.
const LIST_NAME: &str = "Shopping";
const LIST_ID: &str = "list-shopping";
const LIST_ITEM: &str = "milk";

#[derive(Deserialize)]
struct ManifestClip {
    file: String,
    expect: Vec<String>,
}

#[derive(Deserialize)]
struct ManifestClips {
    wake: ManifestClip,
    request_timer_list: ManifestClip,
    request_long: ManifestClip,
    stop: ManifestClip,
    enrol_wake: Vec<String>,
    enrol_sentences: Vec<String>,
    other_speaker_enrol_wake: Vec<String>,
    other_speaker_enrol_sentences: Vec<String>,
}

#[derive(Deserialize)]
struct Manifest {
    set: String,
    wake_phrase: String,
    clips: ManifestClips,
}

/// A recorded clip, and the words the recogniser must hear in it.
struct Clip {
    samples: Vec<i16>,
    expect: Vec<String>,
}

impl Clip {
    /// Whether the text holds every word the clip is expected to say.
    fn heard_in(&self, text: &str) -> bool {
        let text = text.to_lowercase();
        self.expect
            .iter()
            .all(|word| text.contains(&word.to_lowercase()))
    }
}

/// Everything the person and the other speaker say, from the recordings folder.
struct Recordings {
    set: String,
    wake_phrase: String,
    wake: Clip,
    request_timer_list: Clip,
    request_long: Clip,
    stop: Clip,
    enrol_wake: Vec<Vec<i16>>,
    enrol_sentences: Vec<Vec<i16>>,
    other_enrol_wake: Vec<Vec<i16>>,
    other_enrol_sentences: Vec<Vec<i16>>,
}

/// The manifest `set` of the public recordings: speakers who do not say the
/// wake word or the enrolment sentences, so the speaker match is a stand-in.
const STANDIN_SET: &str = "public-standin";

/// A WAV clip of the folder at the audio rate. Panics when it is missing.
fn read_clip(folder: &Path, file: &str) -> Vec<i16> {
    let path = folder.join(file);
    let wav = read_wav(&path)
        .unwrap_or_else(|error| panic!("cannot read the recording {}: {error:?}", path.display()));
    assert!(!wav.samples.is_empty(), "the recording {file} is empty");
    f32_to_i16(&resample(
        &i16_to_f32(&wav.samples),
        wav.sample_rate,
        16_000,
    ))
}

impl Recordings {
    /// Read `manifest.json` of `$HEEM_VOICE_RECORDINGS` and every clip it
    /// names. Panics, with what is missing, when anything is not there.
    fn load() -> Self {
        let folder = PathBuf::from(std::env::var_os(RECORDINGS_ENV).unwrap_or_else(|| {
            panic!("set {RECORDINGS_ENV} to the recordings folder: see apps/server/tests/joined_voice/README.md")
        }));
        let manifest_path = folder.join("manifest.json");
        let text = std::fs::read_to_string(&manifest_path)
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", manifest_path.display()));
        let manifest: Manifest = serde_json::from_str(&text)
            .unwrap_or_else(|error| panic!("{} does not fit: {error}", manifest_path.display()));
        let clip = |entry: &ManifestClip| Clip {
            samples: read_clip(&folder, &entry.file),
            expect: entry.expect.clone(),
        };
        let clips = |files: &[String]| -> Vec<Vec<i16>> {
            files.iter().map(|file| read_clip(&folder, file)).collect()
        };
        let c = &manifest.clips;
        assert_eq!(c.enrol_wake.len(), 5, "five wake word recordings to enrol");
        assert_eq!(
            c.enrol_sentences.len(),
            5,
            "five sentence recordings to enrol"
        );
        assert_eq!(c.other_speaker_enrol_wake.len(), 5);
        assert_eq!(c.other_speaker_enrol_sentences.len(), 5);
        Self {
            set: manifest.set.clone(),
            wake_phrase: manifest.wake_phrase.clone(),
            wake: clip(&c.wake),
            request_timer_list: clip(&c.request_timer_list),
            request_long: clip(&c.request_long),
            // The person is nearer the microphone than the speaker's echo is.
            stop: Clip {
                samples: trimmed_and_scaled(&read_clip(&folder, &c.stop.file)),
                expect: c.stop.expect.clone(),
            },
            enrol_wake: clips(&c.enrol_wake),
            enrol_sentences: clips(&c.enrol_sentences),
            other_enrol_wake: clips(&c.other_speaker_enrol_wake),
            other_enrol_sentences: clips(&c.other_speaker_enrol_sentences),
        }
    }
}

/// One line of the report: what a step of the path is, and whether it is the
/// real part or a stand-in.
fn step(name: &str, real: bool, what: &str) {
    let kind = if real { "REAL" } else { "STAND-IN" };
    eprintln!("STEP {name}: {kind} - {what}");
}

/// A clip as the frames the device sends.
fn frames_of(samples: &[i16]) -> Vec<AudioFrame> {
    samples
        .chunks(FRAME_SAMPLES)
        .map(|chunk| {
            let mut samples = chunk.to_vec();
            samples.resize(FRAME_SAMPLES, 0);
            AudioFrame { samples }
        })
        .collect()
}

/// The person enrols their voice from this desktop: the wake word five times
/// and the five sentences, as `enrolment.submit` says. Panics when the
/// server refuses.
async fn enrol(ui: &mut Ui, wake_phrase: &str, wake: &[Vec<i16>], sentences: &[Vec<i16>]) {
    let mut recordings = Vec::new();
    for clip in wake {
        recordings.push(EnrolmentRecording {
            kind: RecordingKind::WakeWord {
                phrase: wake_phrase.to_string(),
            },
            frames: frames_of(clip),
        });
    }
    for (index, clip) in sentences.iter().enumerate() {
        recordings.push(EnrolmentRecording {
            kind: RecordingKind::Sentence {
                index: u32::try_from(index).unwrap(),
            },
            frames: frames_of(clip),
        });
    }
    ui.send(
        Submit::TYPE,
        serde_json::to_value(Submit { recordings }).unwrap(),
    )
    .await;
    match ui.expect_either::<Done, EnrolmentRefused>(ENROL_WAIT).await {
        Ok(_) => {}
        Err(refused) => panic!("the server refused the enrolment: {}", refused.reason),
    }
}

/// A scripted answer: the text, then done.
fn text_answer(pieces: &[&str]) -> Vec<AiEvent> {
    let mut events: Vec<AiEvent> = pieces
        .iter()
        .map(|piece| AiEvent::Text((*piece).to_string()))
        .collect();
    events.push(AiEvent::Done {
        stop: StopReason::Finished,
    });
    events
}

/// A scripted answer that calls tools, then waits for their results.
fn tool_answer(calls: Vec<(&str, &str, Value)>) -> Vec<AiEvent> {
    let mut events: Vec<AiEvent> = calls
        .into_iter()
        .map(|(id, name, args)| {
            AiEvent::ToolCall(ToolCall {
                id: id.to_string(),
                name: name.to_string(),
                args,
            })
        })
        .collect();
    events.push(AiEvent::Done {
        stop: StopReason::ToolCalls,
    });
    events
}

/// The texts the recogniser ended turns with, without the empty ones (a
/// breath, a click).
fn heard_words(desk: &Desk) -> Vec<String> {
    desk.heard()
        .into_iter()
        .filter(|text| !text.trim().is_empty())
        .collect()
}

/// The person says the wake word alone, the device starts listening, and the
/// person says the request. Asserts that both were heard as the manifest says.
async fn say_wake_then(desk: &Desk, wake: &Clip, request: &Clip) {
    let states_before = desk.states().len();
    let heard_before = heard_words(desk).len();
    desk.room.person_plays(&wake.samples);
    assert!(
        wait_for(WAKE_WAIT, || desk.states()[states_before..]
            .contains(&DeviceState::Listening))
        .await,
        "the wake word wakes the device: states {:?}, heard {:?}",
        desk.states(),
        heard_words(desk)
    );
    let woken_by = heard_words(desk);
    assert!(
        woken_by
            .get(heard_before)
            .is_some_and(|text| wake.heard_in(text)),
        "the wake word was heard as the manifest says ({:?}): {woken_by:?}",
        wake.expect
    );
    desk.room.person_plays(&request.samples);
    assert!(
        wait_for(HEARD_WAIT, || heard_words(desk).len() > heard_before + 1).await,
        "the request was heard: {:?}, states {:?}",
        heard_words(desk),
        desk.states()
    );
    let heard = heard_words(desk);
    assert!(
        request.heard_in(&heard[heard_before + 1]),
        "the request was heard as the manifest says ({:?}): {heard:?}",
        request.expect
    );
}

/// The first noted message of this kind, once it has come.
async fn wait_for_event(desk: &Desk, kind: &str, limit: Duration) -> Option<ServerEvent> {
    wait_for(limit, || desk.events().iter().any(|e| e.kind == kind)).await;
    desk.events().into_iter().find(|event| event.kind == kind)
}

/// What the summoning log says about the device, newest first: the reason
/// code and the person of each decision.
fn summoning_decisions(desk: &Desk) -> Vec<(String, Option<PersonId>)> {
    desk.server
        .state
        .summoning_log
        .recent_for_device(&desk.device, 100)
        .expect("the summoning log reads")
        .into_iter()
        .map(|decision| (decision.reason_code, decision.person))
        .collect()
}

/// How many decisions of the summoning log say a stop word ended an answer.
fn stop_word_decisions(desk: &Desk) -> usize {
    summoning_decisions(desk)
        .iter()
        .filter(|(code, _)| code == "stop_word")
        .count()
}

/// A timer that notes what rings.
#[derive(Default)]
struct RecordingRings(Mutex<Vec<(Ringing, i64)>>);

impl RingSink for RecordingRings {
    fn ring(&self, ringing: Ringing) {
        self.0.lock().unwrap().push((ringing, now_ms()));
    }
}

/// The figure the desk's desktop holds for the assistant, if the server has
/// sent it, read as the page reads it.
async fn held_figure_package(desk: &mut Desk) -> Option<Vec<u8>> {
    let assistant = desk.assistant.clone();
    let read = serde_json::to_value(DeviceFigurePackageRead {
        assistant_id: assistant,
    })
    .unwrap();
    let until = Instant::now() + FIGURE_PACKAGE_WAIT;
    loop {
        let held: DeviceFigurePackage = desk
            .ui()
            .ask(DeviceFigurePackageRead::TYPE, read.clone())
            .await;
        if let Some(base64) = held.package_base64 {
            return Some(STANDARD.decode(base64).expect("the package is base64"));
        }
        if Instant::now() >= until {
            return None;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
}

/// What a real figure did with the messages the server sent the desktop.
struct FigureReplay {
    /// The figure state seen at each step, with the voice state it was in.
    seen: Vec<(DeviceState, String)>,
    /// Every expression and gesture that was held at some step.
    played: Vec<String>,
    /// The tags the figure dropped.
    dropped: Vec<String>,
}

/// Feed the captured `voice.state` and `character.tag` bodies, in the order
/// and at the times they came, into the figure's own drive logic, stepping it
/// at 30 frames a second as the page does. Like the page, it gives the driver
/// no audio position: the speech is played by the desktop, not the page.
fn replay_into_figure(package: &[u8], events: &[ServerEvent]) -> FigureReplay {
    let mut driver = FigureDriver::from_zip(package, 7).expect("the figure package opens");
    let frame_ms = 1000.0 / 30.0;
    let end_ms = events.last().map_or(0, |event| event.at_ms) as f64 + 3000.0;
    let mut now = 0.0;
    let mut next = 0;
    let mut current: Option<DeviceState> = None;
    // The page's audio clock (packages/figure-view/src/drive/heard-clock.ts):
    // the last `voice.played` (seconds heard, at what time), cleared on a stop
    // and when the state leaves Speaking.
    let mut heard: Option<(f64, f64)> = None;
    let mut replay = FigureReplay {
        seen: Vec::new(),
        played: Vec::new(),
        dropped: Vec::new(),
    };
    while now <= end_ms {
        while next < events.len() && events[next].at_ms as f64 <= now {
            let event = &events[next];
            next += 1;
            match event.kind.as_str() {
                "voice.state" => {
                    let state: VoiceState = serde_json::from_value(event.body.clone())
                        .expect("a voice.state body fits");
                    current = Some(state.state);
                    driver.set_voice_state(&state);
                    if state.state != DeviceState::Speaking {
                        heard = None;
                        driver.clear_speech();
                    }
                }
                "voice.played" => {
                    if event.body["playback_stopped"] == json!(true) {
                        heard = None;
                        driver.clear_speech();
                    } else {
                        let samples = event.body["samples_played"].as_u64().unwrap() as f64;
                        // As reportSpeechHeard in drive-player.ts does.
                        driver.set_tag_sample_rate(SPEECH_SAMPLE_RATE as f32);
                        let seconds = samples / f64::from(SPEECH_SAMPLE_RATE);
                        driver.set_confirmed_heard_seconds(seconds);
                        heard = Some((seconds, now));
                    }
                }
                "character.tag" => {
                    let tag: TagEvent = serde_json::from_value(event.body.clone())
                        .expect("a character.tag body fits");
                    driver.add_tag_event(tag);
                }
                _ => {}
            }
        }
        let position = heard.map(|(seconds, at)| seconds + (now - at).clamp(0.0, 150.0) / 1000.0);
        driver.step(1.0 / 30.0, position);
        let status = driver.status();
        if let Some(state) = current {
            replay.seen.push((state, status.figure_state.clone()));
        }
        replay.played.extend(status.expression);
        replay.played.extend(status.gesture);
        replay.dropped = status.dropped_tags;
        now += frame_ms;
    }
    replay
}

/// Write the captured events in the format of the figure view's test page
/// (`packages/figure-view/src/drive/recordings/listen-think-speak.json`), to
/// the path in `HEEM_JOINED_EVENTS_OUT`, if it is set.
fn write_events_for_test_page(events: &[ServerEvent]) {
    let Some(path) = std::env::var_os("HEEM_JOINED_EVENTS_OUT") else {
        return;
    };
    let mut lines = Vec::new();
    let mut speech_started = false;
    for event in events {
        let at_seconds = event.at_ms as f64 / 1000.0;
        match event.kind.as_str() {
            "voice.state" => {
                lines.push(json!({ "at_seconds": at_seconds, "voice_state": event.body }));
                if !speech_started && event.body["state"] == "speaking" {
                    speech_started = true;
                    lines.push(json!({ "at_seconds": at_seconds, "speech_start": true }));
                }
            }
            "character.tag" => {
                lines.push(json!({ "at_seconds": at_seconds, "tag_event": event.body }));
            }
            _ => {}
        }
    }
    let end_seconds = events
        .last()
        .map_or(0.0, |event| event.at_ms as f64 / 1000.0)
        + 3.0;
    let recording = json!({
        "speech_url": "./speech.ogg",
        "speech_sample_rate": SPEECH_SAMPLE_RATE,
        "end_seconds": end_seconds,
        "events": lines,
    });
    std::fs::write(&path, serde_json::to_string_pretty(&recording).unwrap())
        .unwrap_or_else(|error| panic!("cannot write {}: {error}", path.to_string_lossy()));
    eprintln!("wrote the captured events to {}", path.to_string_lossy());
}

/// The wake phrase, the figure and the scripted turns of the first test.
/// Turn 1 is the request for a timer and a list item, with a figure tag in
/// the text it says. Turn 2 is a long answer to be stopped.
fn first_test_answers() -> Vec<Vec<AiEvent>> {
    vec![
        tool_answer(vec![
            (
                "call-timer",
                "timers.set_timer",
                json!({ "duration_seconds": TIMER_SECONDS, "label": "joined path" }),
            ),
            (
                "call-list",
                "lists.add_item",
                json!({ "list": LIST_NAME, "text": LIST_ITEM }),
            ),
        ]),
        text_answer(&[&format!(
            "[[{FIGURE_TAG}]]Your timer is set and {LIST_ITEM} is on the list."
        )]),
        text_answer(&[
            "The lamps along the old street come on one after another at dusk. ",
            "They glow a soft yellow, and the shop windows fill with warm light. ",
            "People walk home slowly, and the air smells of bread and rain. ",
            "Somewhere a bell rings the hour, and the pigeons settle on the roofs. ",
            "The river below the bridge turns dark and quiet, and the boats rest. ",
            "In the square a man closes his stall and counts the coins of the day. ",
            "A child waves from a window, and her mother draws the curtains. ",
            "By nine the whole quarter is calm, and only the lamps are still awake.",
        ]),
    ]
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs HEEM_VOICE_MODELS and HEEM_VOICE_RECORDINGS: see apps/server/tests/joined_voice/README.md"]
async fn joined_voice_path() {
    let recordings = Recordings::load();
    eprintln!("recordings set: {}", recordings.set);
    let standin = recordings.set == STANDIN_SET;
    let real = RealModels::load_joined();
    let script = real.script_with(&recordings.wake_phrase, Some(FIGURE), first_test_answers());
    let (mut desk, store) = Desk::start_through_app_household(script).await;
    let started = Instant::now();
    let person = desk
        .person_desktop
        .as_ref()
        .expect("a household desk has a person's desktop")
        .granted
        .clone();
    let person_id = person
        .person
        .clone()
        .expect("the person's desktop has a person");

    // Step 1: the desktop is started through the app's own wiring.
    step(
        "1 start",
        true,
        "the app's real core with its voice, a real server, the real Moonshine, Silero, Piper and CAM++; \
         a household desk approved by the person's own desktop; the AI answers are scripted",
    );

    // Step 2: enrolment through the real path.
    {
        let person_desktop = desk.person_desktop.as_mut().unwrap();
        enrol(
            &mut person_desktop.ui,
            &recordings.wake_phrase,
            &recordings.enrol_wake,
            &recordings.enrol_sentences,
        )
        .await;
    }
    step(
        "2 enrol",
        !standin,
        &format!(
            "the person's desktop sent enrolment.submit (5 wake word + 5 sentence recordings) and the server accepted it. \
             The recordings are {} (they do not say the wake word or the enrolment sentences if the set is a stand-in)",
            recordings.set
        ),
    );

    // Step 3: the wake word, then the request, and who spoke.
    say_wake_then(&desk, &recordings.wake, &recordings.request_timer_list).await;
    let recognised = wait_for_event(&desk, "speaker.recognised", SPEAKER_WAIT)
        .await
        .unwrap_or_else(|| {
            panic!(
                "the device was told nobody it knows spoke: events {:?}, decisions {:?}, heard {:?}",
                desk.events().iter().map(|e| &e.kind).collect::<Vec<_>>(),
                summoning_decisions(&desk),
                heard_words(&desk)
            )
        });
    assert_eq!(
        recognised.body["person"],
        json!(person_id.0),
        "the voice was taken for the enrolled person"
    );
    assert!(
        summoning_decisions(&desk)
            .iter()
            .any(|(code, who)| code == "speaker_recognised" && who.as_ref() == Some(&person_id)),
        "the summoning log says the enrolled person was recognised: {:?}",
        summoning_decisions(&desk)
    );
    step(
        "3 wake and speaker",
        !standin,
        &format!(
            "the recorded wake word ({}) and request through the room's microphone, heard by Moonshine as {:?}; \
             the device went to Listening; the real CAM++ matched the enrolled person{}",
            recordings.set,
            heard_words(&desk),
            if standin {
                " (STAND-IN: these speakers did not say the enrolled wake word or sentences, so the match is a stand-in)"
            } else {
                ""
            }
        ),
    );

    // Step 4: what the server did with the request.
    let timer_wait = Instant::now();
    let mut timer = None;
    while timer.is_none() && timer_wait.elapsed() < SERVER_WAIT {
        timer = desk
            .server
            .state
            .timers
            .household_timers()
            .into_iter()
            .find(|timer| timer.duration_ms == Some(TIMER_SECONDS * 1000));
        if timer.is_none() {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
    let timer = timer.unwrap_or_else(|| {
        panic!(
            "the timer was not set: {:?}",
            desk.server.state.timers.household_timers()
        )
    });
    assert_eq!(
        timer.ring_on.as_ref(),
        Some(&desk.device),
        "the timer rings on the desk it was asked on"
    );
    let actor = desk
        .server
        .state
        .identity
        .actor(&person.device, Some(&person_id))
        .unwrap();
    let list = ListId(LIST_ID.to_string());
    let mut items = Vec::new();
    let item_wait = Instant::now();
    while !items
        .iter()
        .any(|item: &heem_core::ports::lists::ListItem| item.text == LIST_ITEM)
        && item_wait.elapsed() < SERVER_WAIT
    {
        items = desk.server.state.lists.items(&actor, &list).await.unwrap();
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(
        items.iter().any(|item| item.text == LIST_ITEM),
        "{LIST_ITEM} is on the shopping list: {items:?}"
    );
    step(
        "4 timer and list",
        true,
        "the server's real timers and lists modules hold the timer and the item; the AI's tool calls were scripted",
    );

    // Step 5: the reply is spoken.
    assert!(
        wait_for(REPLY_WAIT, || desk
            .states()
            .contains(&DeviceState::Speaking)
            && desk.room.played_total() > ONE_SECOND)
        .await,
        "the reply is spoken: states {:?}",
        desk.states()
    );
    assert!(
        wait_for(REPLY_WAIT, || desk.answer_over()
            && desk.speaker_caught_up())
        .await,
        "the reply plays out: states {:?}",
        desk.states()
    );
    let reply_heard = desk.room.played_total();
    let tags: Vec<ServerEvent> = desk
        .events()
        .into_iter()
        .filter(|event| event.kind == "character.tag")
        .collect();
    assert!(
        tags.iter().any(|tag| tag.body["tag"] == json!(FIGURE_TAG)),
        "a character.tag reached the desktop: {tags:?}"
    );
    assert!(
        desk.events()
            .iter()
            .any(|event| event.kind == "voice.state" && event.body["state"] == json!("speaking")),
        "a voice.state speaking reached the desktop"
    );
    let states = desk.states_while_answering();
    assert!(
        !states.contains(&DeviceState::Listening),
        "the reply's own sound did not wake it: {states:?}"
    );
    assert!(
        desk.room.state().loud_played > ONE_SECOND / 2,
        "the reply is sound, not silence"
    );
    step(
        "5 reply",
        true,
        &format!(
            "Piper spoke the reply to the room's speaker ({:.1} s), voice.state and character.tag reached the desktop, \
             the echo canceller kept the reply out of the microphone. The voice is {} \
             (the server's default voice amy is not in the models folder)",
            reply_heard as f32 / ONE_SECOND as f32,
            super::tests::JOINED_PIPER_VOICE
        ),
    );

    // Failures of steps that are reported at the end, so later steps still run.
    let mut deferred: Vec<String> = Vec::new();

    // Step 6: a real figure driven by what the server sent.
    let package = held_figure_package(&mut desk).await.unwrap_or_else(|| {
        panic!(
            "step 6: the desktop's core did not hold the {FIGURE} package within {FIGURE_PACKAGE_WAIT:?}"
        )
    });
    let events = desk.events();
    let replay = replay_into_figure(&package, &events);
    write_events_for_test_page(&events);
    for (voice_state, figure_state) in [
        (DeviceState::Listening, "listening"),
        (DeviceState::Thinking, "thinking"),
        (DeviceState::Speaking, "speaking"),
    ] {
        assert!(
            events.iter().any(|event| event.kind == "voice.state"
                && event.body["state"] == json!(voice_state_name(voice_state))),
            "the server sent the state {voice_state:?}: {:?}",
            desk.states()
        );
        assert!(
            replay
                .seen
                .iter()
                .any(|(state, figure)| *state == voice_state && figure == figure_state),
            "the figure was {figure_state} while the device was {voice_state:?}: {:?}",
            replay.seen
        );
    }
    // The tag's effect is asserted at the end of the test, so the steps after
    // this one still run and show what else holds.
    let tag_failed = !replay.played.iter().any(|tag| tag == FIGURE_TAG)
        || replay.dropped.iter().any(|tag| tag == FIGURE_TAG);
    step(
        "6 figure",
        true,
        &format!(
            "{}the figure's own drive logic (heem_figure::drive::FigureDriver, the code the browser runs as wasm) followed the captured \
             voice.state and character.tag; the package is the {FIGURE} the desktop's core holds for the assistant (REAL); \
             not covered: WebGL and the TypeScript glue",
            if tag_failed {
                "FAILED, the tag did not take effect (see the end of the test); the states were followed. "
            } else {
                ""
            },
        ),
    );

    // Step 7: a second reply, and "stop" interrupts it.
    let played_before = desk.room.played_total();
    let states_before = desk.states().len();
    let stops_before = desk.room.stops();
    let reports_before = desk.link.stop_reports().len();
    say_wake_then(&desk, &recordings.wake, &recordings.request_long).await;
    assert!(
        wait_for(REPLY_WAIT, || desk.room.played_total()
            // The echo canceller needs about 5 s of playback to learn the
            // room (see crates/voice/src/echo/tests.rs), so the stop comes later.
            > played_before + 7 * ONE_SECOND
            && desk.states()[states_before..]
                .contains(&DeviceState::Speaking))
        .await,
        "the long reply plays: states {:?}, heard {:?}",
        desk.states(),
        heard_words(&desk)
    );
    let stop_decisions_before = stop_word_decisions(&desk);
    let heard_before_stop = heard_words(&desk).len();
    desk.room.person_plays(&recordings.stop.samples);
    // One throw, no retry. The recogniser hears "stop" over the assistant's
    // voice in 58-87 % of tries (decision 1781), so a miss has a message of its own.
    // Heard means the server's own rule: the whole utterance is the stop word.
    let stop_heard = wait_for(HEARD_WAIT, || {
        heard_words(&desk)
            .iter()
            .skip(heard_before_stop)
            .any(|text| heem_server::bootstrap::is_stop_word(text))
    })
    .await;
    // Once heard, the stop rule must end the answer (a stop-word entry in the
    // summoning log, not a talk-over) and the server must leave Speaking.
    let stopped_by_rule = || {
        stop_word_decisions(&desk) > stop_decisions_before
            && desk.states().last() != Some(&DeviceState::Speaking)
    };
    if !stop_heard {
        // Not REAL and not a stand-in: the step was tried and missed.
        eprintln!(
            "STEP 7 stop: MISSED - \"stop\" was not heard (one throw; decision 1781 accepts 58-87 %): expected {:?}, heard {:?}",
            recordings.stop.expect,
            heard_words(&desk)
        );
        // The later steps still run; the test fails at the end.
        deferred.push(format!(
            "ONLY step 7 missed: \"stop\" was not heard over the reply; heard instead {:?}. \
             Decision 1781 accepts about 58 % per try, so run the test again.",
            heard_words(&desk)
        ));
    } else if wait_for(STOP_WAIT, stopped_by_rule).await {
        assert!(
            wait_for(Duration::from_secs(5), || desk.link.stop_reports().len()
                > reports_before)
            .await,
            "the device says it stopped"
        );
        assert!(desk.room.stops() > stops_before, "the speaker was stopped");
        let played = desk.room.played_total();
        tokio::time::sleep(Duration::from_millis(700)).await;
        assert_eq!(desk.room.played_total(), played, "nothing plays after it");
        step(
            "7 stop",
            !standin,
            &format!(
                "the recorded \"stop\" ({}) said over the long reply was heard by Moonshine, the server left Speaking, \
                 the device reported the stop and the speaker went quiet",
                recordings.set
            ),
        );
    } else {
        // A product fault, not a miss: reported at the end so that steps 8 and 9 still run.
        deferred.push(format!(
            "step 7 PRODUCT FAULT: the server heard exactly a stop word, but the stop rule did not end \
             the answer (stop-word entries {} -> {}): states {:?}, heard {:?}",
            stop_decisions_before,
            stop_word_decisions(&desk),
            desk.states(),
            heard_words(&desk)
        ));
        step("7 stop", false, "FAILED, see the end of the test");
    }

    // Step 8: the timer rings on the desktop, from its own copy.
    let due_at = timer.next_due_at.expect("the timer has a time to ring").0;
    assert!(
        now_ms() < due_at,
        "the timer must still be ahead after the stop step (it is due at {due_at}, now {}): \
         make TIMER_SECONDS longer",
        now_ms()
    );
    let rings = Arc::new(RecordingRings::default());
    let runner = DesktopTimers::new(store.clone(), rings.clone());
    let stop_runner = Arc::new(AtomicBool::new(false));
    let runner_task = tokio::task::spawn_blocking({
        let stop_runner = stop_runner.clone();
        move || {
            let calendar = FixedOffsetCalendar { offset_minutes: 0 };
            while !stop_runner.load(Ordering::SeqCst) {
                if let Err(error) =
                    futures::executor::block_on(runner.step(Timestamp(now_ms()), &calendar))
                {
                    eprintln!("the timer step failed: {error}");
                }
                std::thread::sleep(RING_STEP);
            }
        }
    });
    let ring_wait =
        Duration::from_millis(u64::try_from((due_at - now_ms()).max(0)).unwrap()) + RING_MARGIN;
    let rang = wait_for(ring_wait, || !rings.0.lock().unwrap().is_empty()).await;
    stop_runner.store(true, Ordering::SeqCst);
    runner_task.await.unwrap();
    if !rang {
        panic!(
            "the desktop rang the timer within {ring_wait:?} (the time left + {RING_MARGIN:?}); \
             due at {due_at}, now {}\n{}",
            now_ms(),
            timer_diagnostics(&desk, &store, &timer.id.0).await
        );
    }
    let (ringing, rang_at) = rings.0.lock().unwrap()[0].clone();
    assert_eq!(
        ringing.timer_id, timer.id.0,
        "the timer that rings is the one that was set"
    );
    assert!(
        rang_at >= due_at,
        "it did not ring before it was due: rang at {rang_at}, due {due_at}"
    );
    step(
        "8 ring",
        true,
        &format!(
            "the app's own DesktopTimers over the desk's device store rang timer {} from its synced copy, {} ms after it was due \
             (T = {TIMER_SECONDS} s, margin {} s); the ring sink is a recording one: sound and notification are not covered",
            ringing.timer_id,
            rang_at - due_at,
            RING_MARGIN.as_secs()
        ),
    );

    // Step 9: the item on a second device of the same person.
    let mut second = PersonDesktop::another(&desk.server, desk.sink()).await;
    assert_eq!(
        second.granted.person.as_ref(),
        Some(&person_id),
        "the second device is the same person's"
    );
    let item_there = |lists: &DeviceLists| {
        lists.lists.iter().any(|list| {
            list.list_name == LIST_NAME && list.lines.iter().any(|line| line.item_text == LIST_ITEM)
        })
    };
    let second_wait = Instant::now();
    let mut lists = DeviceLists {
        lists: Vec::new(),
        ended_shares: Vec::new(),
    };
    while !item_there(&lists) && second_wait.elapsed() < SECOND_DEVICE_WAIT {
        lists = second.ui.ask("device_copy.lists_read", json!({})).await;
        if !item_there(&lists) {
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
    }
    assert!(
        item_there(&lists),
        "{LIST_ITEM} reached the second device's lists: {lists:?}"
    );
    let stored = second.store.stored_list_items(&list).unwrap();
    assert!(
        stored.iter().any(|item| item.item_text == LIST_ITEM),
        "the second device's own tables hold {LIST_ITEM}: {stored:?}"
    );
    step(
        "9 second device",
        true,
        "a second real core of the app, signed in as the same person, took the list through the app's real sync and list copy; \
         the page's own read (device_copy.lists_read) and the tables hold the item",
    );

    // Step 10: what this run proved, and what it did not.
    eprintln!(
        "SUMMARY (whole run {:.0} s)",
        started.elapsed().as_secs_f32()
    );
    step(
        "10 AI",
        false,
        "the AI provider is scripted: no paid call is made, so the model's choice of tool and of words is not tested",
    );
    step(
        "10 recordings",
        !standin,
        &format!(
            "recordings set {:?}: the speech is human; if the set is the public stand-in, the speakers are LibriSpeech readers who do not say the wake word or the enrolment sentences, and the stop is a Speech Commands clip",
            recordings.set
        ),
    );
    step(
        "10 figure package",
        true,
        "the package the desktop's core holds for the assistant",
    );
    step(
        "10 rendering",
        false,
        "not covered: WebGL and the TypeScript glue that draw the figure",
    );
    desk.server.shutdown().await;

    // Step 6, the tag's effect (see there).
    if !replay.played.iter().any(|tag| tag == FIGURE_TAG) {
        deferred.push(format!(
            "step 6: the tag {FIGURE_TAG} took effect on the figure: played {:?}, dropped {:?}",
            replay.played, replay.dropped
        ));
    }
    if replay.dropped.iter().any(|tag| tag == FIGURE_TAG) {
        deferred.push(format!(
            "step 6: the tag {FIGURE_TAG} was not dropped: {:?}",
            replay.dropped
        ));
    }
    assert!(deferred.is_empty(), "{}", deferred.join("\n"));
}

/// What holds a timer, for the message of a failed ring: the desk's own copy
/// of the row, the timer events the desk's store holds, the server's own row
/// and the timer events in the server's log for the desk.
async fn timer_diagnostics(desk: &Desk, store: &Arc<DeviceStore>, timer_id: &str) -> String {
    let mut text = String::new();
    let about_timer = |event: &LogEvent| {
        event
            .record_key
            .as_deref()
            .is_some_and(|key| key.ends_with(timer_id))
    };
    match store.load_timers() {
        Ok(rows) => {
            for row in rows.iter().filter(|row| row.timer_id.0 == timer_id) {
                text.push_str(&format!(
                    "desk copy: state {:?}, next_due_at {:?}, last_rang_due_at {:?}, switched_on {}, \
                     ring_on {:?}, set_on {:?}, snoozed {:?}, ringing {:?}, this device {:?}\n",
                    row.timer_state,
                    row.next_due_at,
                    row.last_rang_due_at,
                    row.switched_on,
                    row.ring_on_device_id,
                    row.set_on_device_id,
                    row.snoozed,
                    row.ringing,
                    desk.device
                ));
            }
        }
        Err(error) => text.push_str(&format!("desk copy: cannot read: {error}\n")),
    }
    let sync = SyncClient::new(store.sync_stores());
    match ReadPositionStore::all(&**store).await {
        Ok(positions) => {
            for position in positions {
                let applied = store.timer_applied_seq(&position.log);
                text.push_str(&format!(
                    "desk store log {:?}: read to {:?}, timers applied to {:?}\n",
                    position.log, position.after, applied
                ));
                for event in sync
                    .events(&position.log, Seq(0))
                    .await
                    .unwrap_or_default()
                    .iter()
                {
                    let data = if about_timer(event) {
                        event.data.to_string()
                    } else {
                        String::new()
                    };
                    text.push_str(&format!(
                        "  desk store event {} {} at {:?}: {data}\n",
                        event.seq.0, event.kind, event.at
                    ));
                }
            }
        }
        Err(error) => text.push_str(&format!("desk store logs: cannot read: {error}\n")),
    }
    for timer in desk
        .server
        .state
        .timers
        .household_timers()
        .iter()
        .filter(|timer| timer.id.0 == timer_id)
    {
        text.push_str(&format!(
            "server row: state {:?}, next_due_at {:?}, ring_on {:?}\n",
            timer.state, timer.next_due_at, timer.ring_on
        ));
    }
    let log = &desk.server.state.event_log;
    for log_id in log.logs_for(&desk.device).await.unwrap_or_default() {
        for event in log
            .read(&desk.device, &log_id, Seq(0), 10_000)
            .await
            .unwrap_or_default()
            .iter()
        {
            // The other events show what else was stored, and when.
            let data = if about_timer(event) {
                event.data.to_string()
            } else {
                String::new()
            };
            text.push_str(&format!(
                "server log {log_id:?} event {} {} at {:?}: {data}\n",
                event.seq.0, event.kind, event.at
            ));
        }
    }
    text
}

/// The name a voice state has on the wire.
fn voice_state_name(state: DeviceState) -> &'static str {
    match state {
        DeviceState::Idle => "idle",
        DeviceState::Listening => "listening",
        DeviceState::Thinking => "thinking",
        DeviceState::Speaking => "speaking",
        DeviceState::FollowUp => "follow_up",
        DeviceState::Refusing => "refusing",
        DeviceState::Ringing => "ringing",
    }
}

/// The negative control: the enrolled voice is another person's, so the
/// voice of the recordings is not recognised, and the turn is not the
/// person's.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs HEEM_VOICE_MODELS and HEEM_VOICE_RECORDINGS: see apps/server/tests/joined_voice/README.md"]
async fn joined_voice_other_speaker_not_recognised() {
    let recordings = Recordings::load();
    eprintln!("recordings set: {}", recordings.set);
    let real = RealModels::load_joined();
    let script = real.script_with(
        &recordings.wake_phrase,
        None,
        vec![text_answer(&["Hello, I do not know your voice yet."])],
    );
    let (mut desk, _store) = Desk::start_through_app_household(script).await;
    let person_id = desk
        .person_desktop
        .as_ref()
        .expect("a household desk has a person's desktop")
        .granted
        .person
        .clone()
        .expect("the person's desktop has a person");

    // The person's voiceprint is made from the other speaker's recordings.
    {
        let person_desktop = desk.person_desktop.as_mut().unwrap();
        enrol(
            &mut person_desktop.ui,
            &recordings.wake_phrase,
            &recordings.other_enrol_wake,
            &recordings.other_enrol_sentences,
        )
        .await;
    }
    step(
        "enrol",
        recordings.set != STANDIN_SET,
        &format!(
            "the person's desktop enrolled with the other speaker's recordings (set {})",
            recordings.set
        ),
    );

    say_wake_then(&desk, &recordings.wake, &recordings.request_timer_list).await;
    // The match is made when the request ends: wait for the device to be told.
    assert!(
        wait_for(SPEAKER_WAIT, || desk
            .events()
            .iter()
            .any(
                |event| event.kind == "speaker.guest" || event.kind == "speaker.recognised"
            ))
        .await,
        "the device was told who spoke: events {:?}, decisions {:?}",
        desk.events().iter().map(|e| &e.kind).collect::<Vec<_>>(),
        summoning_decisions(&desk)
    );
    let kinds: Vec<String> = desk.events().into_iter().map(|event| event.kind).collect();
    assert!(
        !kinds.iter().any(|kind| kind == "speaker.recognised"),
        "the voice was not taken for the person: {:?}",
        desk.events()
    );
    assert!(
        kinds.iter().any(|kind| kind == "speaker.guest"),
        "the device was told a guest spoke: {kinds:?}"
    );
    let decisions = summoning_decisions(&desk);
    assert!(
        decisions
            .iter()
            .any(|(code, _)| code == "unrecognised_as_guest"),
        "the summoning log says the voice was not recognised: {decisions:?}"
    );
    assert!(
        !decisions
            .iter()
            .any(|(code, who)| code == "speaker_recognised" || who.as_ref() == Some(&person_id)),
        "the summoning log never names the person: {decisions:?}"
    );
    step(
        "other speaker",
        recordings.set != STANDIN_SET,
        "the real CAM++ did not match this voice to the voiceprint of another speaker: the device was told Guest and the log says unrecognised",
    );
    desk.server.shutdown().await;
}
