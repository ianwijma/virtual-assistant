//! Whether the screen is shared or recorded, as PipeWire tells it.
//!
//! On Wayland an application gets the picture of a screen or a window as a
//! PipeWire stream, made by the desktop or its portal. So such a stream means
//! that something is shared. On GNOME and KDE there is no other way. On other
//! desktops a program can also copy the screen directly, and on X11 every
//! program can, which nobody notices.
//!
//! PipeWire's own `pw-dump` is asked. It keeps running (`--monitor`) to say at
//! once that a stream came. An older one (PipeWire 0.3) does not say that a
//! stream went, so while there is one a whole new answer is asked every two
//! seconds.
//!
//! Which screen or window is shared is not known.

use std::io::{BufRead, BufReader, Read};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::card_text::Noticing;
use crate::child_environment::command;

const PW_DUMP: &str = "pw-dump";
/// How often it is asked whether a stream is still there.
const CHECK_STREAM: Duration = Duration::from_secs(2);
/// How long to wait after PipeWire did not answer.
const TRY_AGAIN: Duration = Duration::from_secs(5);
/// Nothing is shared, and the `pw-dump` that keeps running says when that
/// changes. This is for one that hangs: "not shared" gets no older than this.
const CHECK_QUIET: Duration = Duration::from_secs(20);
/// How long one answer may take. It takes a few hundredths of a second. It is
/// less than the time the GNOME extension keeps the cards out of sight
/// (`HIDDEN_AT_START_MS`).
const ANSWER_TIMEOUT: Duration = Duration::from_secs(1);
/// The largest answer that is read, in bytes. A usual one is below a tenth.
const LARGEST_ANSWER: u64 = 8 * 1024 * 1024;

/// The programs that show small live pictures of windows to the person, such
/// as the task bar of KDE. That is not sharing.
const OWN_PICTURES: [&str; 1] = ["plasmashell"];

/// How well this desktop tells that the screen is shared.
pub fn noticing() -> Noticing {
    let has_program = std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|dir| dir.join(PW_DUMP).is_file()));
    let is_wayland = std::env::var("XDG_SESSION_TYPE").is_ok_and(|kind| kind == "wayland")
        || std::env::var_os("WAYLAND_DISPLAY").is_some();
    let desktops = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    noticing_on(has_program, is_wayland, &desktops)
}

fn noticing_on(has_program: bool, is_wayland: bool, desktops: &str) -> Noticing {
    let only_through_the_desktop = desktops
        .split(':')
        .any(|name| name.eq_ignore_ascii_case("GNOME") || name.eq_ignore_ascii_case("KDE"));
    if !has_program {
        Noticing::Never
    } else if !is_wayland {
        Noticing::Rarely
    } else if only_through_the_desktop {
        Noticing::Always
    } else {
        Noticing::Mostly
    }
}

/// Report whether the screen is shared: the first answer, and every change.
/// None while PipeWire does not answer.
pub fn watch(report: impl Fn(Option<bool>) + Send + 'static) {
    let told = Arc::new(Told(Mutex::new(Telling {
        signs: 0,
        last: None,
        report: Box::new(report),
    })));
    let spawned = std::thread::Builder::new()
        .name("heem-shared-screen".to_owned())
        .spawn(move || follow(&told));
    if let Err(error) = spawned {
        eprintln!("heem: could not follow whether the screen is shared: {error}");
    }
}

/// What was told last. Two threads tell: the one that reads the signs, at once,
/// and the one that asks, which can take a while.
struct Told(Mutex<Telling>);

struct Telling {
    /// How many signs of a share came so far.
    signs: u64,
    last: Option<Option<bool>>,
    report: Box<dyn Fn(Option<bool>) + Send>,
}

impl Telling {
    fn tell(&mut self, shared: Option<bool>) {
        if self.last != Some(shared) {
            if shared.is_none() {
                eprintln!("heem: PipeWire does not say whether the screen is shared");
            }
            self.last = Some(shared);
            (self.report)(shared);
        }
    }
}

impl Told {
    fn lock(&self) -> MutexGuard<'_, Telling> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A first sign of a share counts before the question whether it is one:
    /// each moment shows the text to others.
    fn sign(&self) {
        let mut telling = self.lock();
        telling.signs += 1;
        telling.tell(Some(true));
    }

    /// To be read before a question, for [`Told::answer`].
    fn signs(&self) -> u64 {
        self.lock().signs
    }

    /// The answer to a question that was asked after this many signs.
    fn answer(&self, signs_before: u64, shared: Option<bool>) {
        let mut telling = self.lock();
        match shared {
            // It knows nothing of a sign that came since. The next one does.
            Some(false) if telling.signs != signs_before => {}
            Some(shared) => telling.tell(Some(shared)),
            // It takes the place of an older "not shared". "Shared" stands
            // until an answer says otherwise.
            None if telling.last != Some(Some(true)) => telling.tell(None),
            None => {}
        }
    }
}

fn follow(told: &Arc<Told>) {
    let mut monitor: Option<Monitor> = None;
    loop {
        if monitor.is_none() {
            // Before the first question, so no stream comes between the two.
            monitor = Monitor::start(told.clone());
        }
        let signs_before = told.signs();
        let streams = ask();
        told.answer(
            signs_before,
            streams.as_ref().map(|streams| streams.is_shared),
        );
        let wait = match &streams {
            None => TRY_AGAIN,
            Some(streams) if streams.any => CHECK_STREAM,
            Some(_) if monitor.is_none() => TRY_AGAIN,
            Some(_) => CHECK_QUIET,
        };
        let Some(running) = &monitor else {
            std::thread::sleep(wait);
            continue;
        };
        match running.streams_came.recv_timeout(wait) {
            // One question answers every sign that came so far.
            Ok(()) => running.streams_came.try_iter().for_each(drop),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                // PipeWire ended, or starts again.
                monitor = None;
                std::thread::sleep(Duration::from_millis(500));
            }
        }
    }
}

/// The `pw-dump` that keeps running.
struct Monitor {
    process: Child,
    /// One message for each line about a video stream. It closes with the
    /// process.
    streams_came: Receiver<()>,
}

impl Monitor {
    fn start(told: Arc<Told>) -> Option<Self> {
        let mut process = command(PW_DUMP)
            .args(["--monitor", "--no-colors"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let lines = BufReader::new(process.stdout.take()?).lines();
        let (tell, streams_came) = channel();
        std::thread::Builder::new()
            .name("heem-shared-screen-lines".to_owned())
            .spawn(move || {
                for line in lines.map_while(Result::ok) {
                    if !is_about_video(&line) {
                        continue;
                    }
                    // Here, since a question may be under way there.
                    told.sign();
                    if tell.send(()).is_err() {
                        return;
                    }
                }
            })
            .ok()?;
        Some(Self {
            process,
            streams_came,
        })
    }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

/// Whether a line may be about a stream of a screen. A camera's line looks the
/// same: the whole answer tells the two apart.
fn is_about_video(line: &str) -> bool {
    line.contains("\"media.class\"")
        && (line.contains("\"Stream/Output/Video") || line.contains("\"Video/Source"))
}

/// The pictures of screens and windows that PipeWire passes on now.
#[derive(Debug, PartialEq, Eq)]
struct Streams {
    any: bool,
    /// One of them goes to more than the desktop's own small pictures.
    is_shared: bool,
}

/// None when PipeWire gave no whole answer in time.
fn ask() -> Option<Streams> {
    let mut pw_dump = command(PW_DUMP);
    pw_dump.arg("--no-colors");
    let answer = output_in_time(pw_dump, ANSWER_TIMEOUT, LARGEST_ANSWER)?;
    let objects: Vec<Value> = serde_json::from_slice(&answer).ok()?;
    // Without its core object it is no answer of PipeWire.
    objects
        .iter()
        .any(|object| object["type"] == "PipeWire:Interface:Core")
        .then(|| streams_in(&objects))
}

/// What a program writes, when it ends well within this time and writes no more
/// than `largest` bytes. It is ended otherwise, and never left behind.
fn output_in_time(mut program: Command, time: Duration, largest: u64) -> Option<Vec<u8>> {
    let until = Instant::now() + time;
    let mut process = program
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let (tell, told) = channel();
    if let Some(stdout) = process.stdout.take() {
        // A thread of its own: a read cannot be given a time. It ends with the
        // process at the latest.
        let _ = std::thread::Builder::new()
            .name("heem-shared-screen-answer".to_owned())
            .spawn(move || {
                let mut written = Vec::new();
                let read = stdout.take(largest + 1).read_to_end(&mut written);
                let _ = tell.send(read.is_ok().then_some(written));
            });
    }
    let written = told.recv_timeout(time).ok().flatten();
    let ended = loop {
        match process.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) if written.is_some() && Instant::now() < until => {
                std::thread::sleep(Duration::from_millis(5));
            }
            _ => {
                let _ = process.kill();
                let _ = process.wait();
                break false;
            }
        }
    };
    written.filter(|written| ended && written.len() as u64 <= largest)
}

fn streams_in(objects: &[Value]) -> Streams {
    let screens: Vec<&Value> = objects.iter().filter(|node| is_of_a_screen(node)).collect();
    Streams {
        any: !screens.is_empty(),
        is_shared: screens.iter().any(|screen| {
            let mut readers = objects
                .iter()
                .filter(|link| link["info"]["output-node-id"] == screen["id"])
                .filter(|link| link["info"]["output-node-id"].is_u64())
                .map(|link| program_of(objects, &link["info"]["input-node-id"]))
                .peekable();
            // Nobody reads it yet: it is about to be shared.
            readers.peek().is_none()
                || readers
                    .any(|program| program.is_none_or(|program| !OWN_PICTURES.contains(&program)))
        }),
    }
}

/// Whether this is a stream of a screen or a window. A desktop gives it as
/// `Stream/Output/Video` (GNOME, KDE, niri) or `Video/Source` (the portals of
/// Sway, Hyprland and COSMIC). A camera is a `Video/Source` too, of a device.
fn is_of_a_screen(node: &Value) -> bool {
    let props = &node["info"]["props"];
    let class = props["media.class"].as_str().unwrap_or_default();
    (class == "Stream/Output/Video" || class.starts_with("Video/Source"))
        && props["device.api"].is_null()
        && props["device.id"].is_null()
}

/// The program that a node belongs to: named on the node itself, or on its
/// client.
fn program_of<'a>(objects: &'a [Value], node_id: &Value) -> Option<&'a str> {
    let with_id = |id: &Value| objects.iter().find(|object| object["id"] == *id);
    let program =
        |object: &'a Value| object["info"]["props"]["application.process.binary"].as_str();
    let node = with_id(node_id)?;
    program(node).or_else(|| program(with_id(&node["info"]["props"]["client.id"])?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn node(id: u32, props: Value) -> Value {
        json!({ "id": id, "type": "PipeWire:Interface:Node", "info": { "props": props } })
    }

    fn link(from: u32, to: u32) -> Value {
        json!({ "id": 90, "type": "PipeWire:Interface:Link",
                "info": { "output-node-id": from, "input-node-id": to } })
    }

    fn shared(objects: &[Value]) -> bool {
        streams_in(objects).is_shared
    }

    #[test]
    fn a_stream_of_a_screen_is_told_from_a_camera_and_from_sound() {
        // As GNOME 42 to 51 has it.
        let gnome = json!({ "media.class": "Stream/Output/Video",
                            "media.name": "meta-screen-cast-src", "node.name": "gnome-shell" });
        assert!(shared(&[node(37, gnome)]));
        // As the portal of Sway has it.
        assert!(shared(&[node(
            40,
            json!({ "media.class": "Video/Source" })
        )]));
        for other in [
            json!({ "media.class": "Video/Source", "device.api": "v4l2" }),
            json!({ "media.class": "Video/Source", "device.api": "libcamera" }),
            json!({ "media.class": "Stream/Input/Video" }),
            json!({ "media.class": "Stream/Output/Audio" }),
            json!({}),
        ] {
            assert!(!streams_in(&[node(41, other.clone())]).any, "{other}");
        }
        // An object without `info`, as an older version gives for one that went.
        assert!(!shared(&[json!({ "id": 5, "info": null })]));
    }

    #[test]
    fn the_small_pictures_of_the_task_bar_are_not_sharing() {
        let screen = node(30, json!({ "media.class": "Stream/Output/Video" }));
        let reader = |id, client| {
            node(
                id,
                json!({ "media.class": "Stream/Input/Video", "client.id": client }),
            )
        };
        let client = |id: u32, program| {
            json!({ "id": id, "type": "PipeWire:Interface:Client",
                    "info": { "props": { "application.process.binary": program } } })
        };
        let mut objects = vec![
            screen,
            reader(31, 50),
            client(50, "plasmashell"),
            link(30, 31),
        ];
        let only_the_task_bar = Streams {
            any: true,
            is_shared: false,
        };
        assert_eq!(streams_in(&objects), only_the_task_bar);
        objects.extend([reader(32, 51), client(51, "firefox"), link(30, 32)]);
        assert!(shared(&objects));
        // A reader that says nothing of itself counts.
        assert!(shared(&[
            node(30, json!({ "media.class": "Stream/Output/Video" })),
            link(30, 33)
        ]));
    }

    #[test]
    fn a_sign_counts_at_once_and_an_older_answer_does_not_undo_it() {
        let (tell, heard) = channel();
        let told = Told(Mutex::new(Telling {
            signs: 0,
            last: None,
            report: Box::new(move |shared| tell.send(shared).unwrap()),
        }));
        told.answer(told.signs(), Some(false));
        // A share starts while the next question is under way.
        let before = told.signs();
        told.sign();
        told.answer(before, Some(false));
        // The question after it hangs.
        told.answer(told.signs(), None);
        assert_eq!(
            heard.try_iter().collect::<Vec<_>>(),
            [Some(false), Some(true)]
        );
        told.answer(told.signs(), Some(false));
        told.answer(told.signs(), None);
        assert_eq!(heard.try_iter().collect::<Vec<_>>(), [Some(false), None]);
    }

    #[test]
    fn only_gnome_and_kde_on_wayland_always_notice() {
        let on = |is_wayland, desktops| noticing_on(true, is_wayland, desktops);
        assert_eq!(on(true, "ubuntu:GNOME"), Noticing::Always);
        assert_eq!(on(true, "KDE"), Noticing::Always);
        assert_eq!(on(true, "sway"), Noticing::Mostly);
        assert_eq!(on(false, "pop:GNOME"), Noticing::Rarely);
        assert_eq!(noticing_on(false, true, "GNOME"), Noticing::Never);
    }

    #[test]
    fn a_line_about_a_video_stream_is_noticed() {
        assert!(is_about_video(
            r#"        "media.class": "Stream/Output/Video","#
        ));
        assert!(!is_about_video(
            r#"        "media.class": "Stream/Output/Audio","#
        ));
        assert!(!is_about_video(r#"        "media.name": "Video","#));
    }

    #[test]
    fn a_program_that_hangs_fails_or_writes_too_much_gives_no_answer() {
        let of = |script: &str| {
            let mut shell = Command::new("sh");
            shell.args(["-c", script]);
            let before = Instant::now();
            let output = output_in_time(shell, Duration::from_millis(500), 10);
            assert!(before.elapsed() < Duration::from_secs(5), "{script}");
            output
        };
        assert_eq!(of("printf ready").as_deref(), Some(&b"ready"[..]));
        for script in [
            "printf ready; exec sleep 30",
            "exec >&-; exec sleep 30",
            "printf ready; exit 1",
            "printf 'more than ten'",
            "exec yes",
        ] {
            assert_eq!(of(script), None, "{script}");
        }
    }
}
