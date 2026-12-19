//! The fake check of the joined screens (milestone 2): every row of the fake
//! inventory (docs/implementation-packages.md, "The fake inventory") is
//! checked against the source, so no shipped program constructs a stand-in
//! outside tests, stories and the demo.
//!
//! Rows that are not done in code have no assertion here: they are left out
//! on purpose, so this test never passes for a stand-in that is still shipped.
//! Rows that belong to milestone 3 or to issue 30 are named in comments.

use std::fs;
use std::path::{Path, PathBuf};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(relative: &str) -> String {
    let path = repo().join(relative);
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// The text of a Rust file before its first `#[cfg(test)]` line, without comment lines.
fn shipped_part(text: &str) -> String {
    text.lines()
        .take_while(|line| line.trim() != "#[cfg(test)]")
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn source_files(folder: &Path, extension: &str, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_dir() {
            if name != "tests" && name != "node_modules" && name != "gen" {
                source_files(&path, extension, found);
            }
        } else if name.ends_with(extension)
            && name != "tests.rs"
            && name != "testing.rs"
            && !name.ends_with("_tests.rs")
            && !name.ends_with(&format!(".test{extension}"))
            && !name.ends_with(&format!(".stories{extension}"))
        {
            found.push(path);
        }
    }
}

/// Every file of a folder with the extension, outside tests: (relative name, shipped text).
fn shipped_files(relative_folder: &str, extension: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    source_files(&repo().join(relative_folder), extension, &mut found);
    found
        .into_iter()
        .map(|path| {
            let text = fs::read_to_string(&path).unwrap();
            let shipped = if extension == ".rs" {
                shipped_part(&text)
            } else {
                text
            };
            (path.display().to_string(), shipped)
        })
        .collect()
}

fn exists(relative: &str) -> bool {
    repo().join(relative).exists()
}

/// A name that starts with `Fake` and a capital: `FakeLists`, `FakeClock`.
fn names_a_fake(text: &str) -> bool {
    text.match_indices("Fake").any(|(at, _)| {
        let before_ok = text[..at]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_alphanumeric() && c != '_');
        let after = text[at + 4..].chars().next();
        before_ok && after.is_some_and(|c| c.is_ascii_uppercase())
    })
}

// Rows: FakeLists, timers, notifications, approvals, feedback, speech, summoner,
// voice session, reply tags, enrolment (server).
fn server_builds_the_real_services() {
    for (name, text) in shipped_files("apps/server/src", ".rs") {
        assert!(
            !names_a_fake(&text),
            "{name} names a Fake type outside tests"
        );
        assert!(
            !text.contains("heem_core::fakes"),
            "{name} uses heem_core::fakes outside tests"
        );
    }
    let state = read("apps/server/src/bootstrap/state.rs");
    for call in [
        "ListsEventLog::new(",
        "TimerService::new(",
        "NotificationService::new(",
        "ApprovalService::new(",
        "FeedbackService::new(",
        "build_summoner(",
        "VoiceWiring",
        "SpeakerReports",
    ] {
        assert!(
            state.contains(call),
            "bootstrap/state.rs does not build {call}"
        );
    }
    assert!(
        read("apps/server/src/bootstrap/speech.rs").contains("fn build_speech_engines("),
        "the speech engines are not built in bootstrap/speech.rs"
    );
    assert!(
        read("apps/server/src/bootstrap/voice.rs").contains("pub fn build_summoner("),
        "the summoner is not built in bootstrap/voice.rs"
    );
}

// Row: approvals/mod.rs re-exported fakes.
fn approvals_have_no_fakes_file() {
    assert!(!exists("apps/server/src/approvals/fakes.rs"));
    assert!(!read("apps/server/src/approvals/mod.rs").contains("fakes"));
}

// Row: fixed model instructions (decision 1017).
fn model_instructions_come_from_the_harness() {
    let turn = read("apps/server/src/conversation/turn.rs");
    assert!(turn.contains("use crate::harness::instructions::instructions;"));
    assert!(turn.contains("instructions(&assistant, &from.capabilities)"));
}

// Rows: waiting devices and sign-in codes kept in a table.
fn sign_in_codes_and_waiting_devices_are_tables() {
    let migration = read("apps/server/migrations/12-sign-in-codes-and-waiting-devices/up.sql");
    assert!(migration.contains("CREATE TABLE sign_in_codes"));
    assert!(migration.contains("CREATE TABLE waiting_devices"));
    assert!(read("apps/server/src/pairing/codes.rs").contains("sign_in_codes"));
    assert!(read("apps/server/src/pairing/waiting.rs").contains("INSERT INTO waiting_devices"));
}

// Rows: fake core and reference conversation, only in debug builds.
fn desktop_fake_core_is_debug_only() {
    let lib = read("apps/client/src-tauri/src/lib.rs");
    assert!(lib.contains("#[cfg(debug_assertions)]\nmod fake_core;"));
    assert!(lib.contains("#[cfg(debug_assertions)]\nuse fake_core::FakeCore;"));
    assert!(
        lib.contains("#[cfg(debug_assertions)]\nuse heem_core::fakes::reference_conversation;")
    );
    assert!(lib.contains("#[cfg(debug_assertions)]\nfn use_fake_core() -> bool"));
    for (name, text) in shipped_files("apps/client/src-tauri/src", ".rs") {
        if name.ends_with("/lib.rs") || name.ends_with("/fake_core.rs") {
            continue;
        }
        assert!(
            !text.contains("fake_core") && !text.contains("reference_conversation"),
            "{name} uses the fake core"
        );
    }
}

// Row: no microphone or speaker in the desktop app.
fn desktop_uses_the_microphone_and_speaker() {
    assert!(read("apps/client/src-tauri/Cargo.toml").contains("device-sound"));
    let lib = read("apps/client/src-tauri/src/lib.rs");
    assert!(lib.contains("use heem_voice::audio::device::{DeviceSoundIn, DeviceSoundOut};"));
    assert!(lib.contains("DeviceSoundOut::new()"));
    assert!(lib.contains("DeviceSoundIn::new()"));
}

// Row: no stored listening setting, push-to-talk key or lock check (decision 1469).
fn desktop_listening_setting_exists() {
    for file in ["store.rs", "shortcut.rs", "lock_check.rs", "commands.rs"] {
        assert!(exists(&format!(
            "apps/client/src-tauri/src/listening/{file}"
        )));
    }
}

// Row: no microphone or speaker on the phone (Android voice service, done).
fn phone_has_a_voice_service() {
    let base = "apps/client/src-tauri/gen/android/app/src/main/java/app/heem/client/voice";
    assert!(exists(&format!("{base}/VoiceService.kt")));
}

// Rows: browser run fakes, only in development builds.
fn browser_fakes_are_development_only() {
    let bridge = read("apps/client/src/bridge.ts");
    assert!(
        bridge.contains("if (import.meta.env.DEV) return createBridge(lazyFakeCoreTransport());")
    );
    let app = read("apps/client/src/App.tsx");
    assert!(app.contains("import.meta.env.DEV && inMock ? devNotificationFeed()"));
    assert!(exists("scripts/check-release-fakes.sh"));
    // The fake settings store is only imported by its own test.
    for (name, text) in shipped_files("apps/client/src", ".ts")
        .into_iter()
        .chain(shipped_files("apps/client/src", ".tsx"))
    {
        if name.ends_with("/settings/store.ts") {
            continue;
        }
        assert!(
            !text.contains("fakeSettingsStore"),
            "{name} uses the fake settings store"
        );
    }
    assert!(
        shipped_files("apps/client/src", ".tsx")
            .iter()
            .any(|(_, text)| text.contains("bridgeSettingsStore"))
    );
}

// Row: fixed server list in place of mDNS; rooms from the server.
fn set_up_uses_mdns_and_the_servers_rooms() {
    let search = read("apps/client/src/setup/serverSearch.ts");
    assert!(search.contains("if (import.meta.env.DEV && (walk || !inTauri))"));
    let rooms = read("apps/client/src/setup/rooms.ts");
    assert!(rooms.contains("bridge.request(\"rooms.list\""));
}

// Row: drawn photo stand-in. A stand-in is drawn only for `photo === true`,
// and no shipped caller passes `true` (stories do).
fn no_shipped_caller_passes_the_photo_stand_in() {
    for folder in ["apps/client/src", "apps/web-admin/src", "packages/ui/src"] {
        for (name, text) in shipped_files(folder, ".tsx") {
            assert!(
                !text.contains("photo={true}") && !text.contains("photo: true"),
                "{name} passes the photo stand-in"
            );
        }
    }
}

/// The lines of `Frame.tsx` that build a fake: each sits on the `!onServer`
/// side of a ternary, and `onServer` is `!import.meta.env.DEV`.
const FRAME_FAKE_LINES: &[&str] = &[
    "assistantsApi: createFakeAssistantsApi(),",
    "aiProvidersApi: createFakeAiProvidersApi(),",
    "speechApi: createFakeSpeechApi(),",
    ": createFakeVaultApi([\"openrouter_api_key\"]),",
    "onServer ? createServerLogsApi(bridge) : createFakeLogsApi(),",
    "onServer ? createServerVendorToolsApi(bridge) : createFakeVendorToolsApi(),",
    ": createFakeFeaturesInterface(),",
];

// Row: the admin panel's served build. A `createFake...(` call in shipped
// panel code is on a `import.meta.env.DEV` branch (the line, or one of the two
// lines above it), or is one of the `Frame.tsx` lines above. Previews, e2e
// helpers and the fake definitions are not shipped.
fn admin_panel_builds_no_fake_in_production() {
    let mut files = shipped_files("apps/web-admin/src", ".ts");
    files.extend(shipped_files("apps/web-admin/src", ".tsx"));
    for (name, text) in files {
        if name.ends_with("/preview.tsx") || name.contains("/e2e/") {
            continue;
        }
        let lines: Vec<&str> = text.lines().collect();
        for (at, line) in lines.iter().enumerate() {
            let calls_a_fake = line.contains("createFake")
                && line.contains('(')
                && !line.contains("function createFake")
                && !line.trim_start().starts_with("import ")
                && !line.trim_start().starts_with("export ");
            if !calls_a_fake {
                continue;
            }
            let guarded = lines[at.saturating_sub(2)..=at]
                .iter()
                .any(|near| near.contains("import.meta.env.DEV"));
            let in_frame = name.ends_with("/frame/Frame.tsx")
                && FRAME_FAKE_LINES.contains(&line.trim())
                && text.contains("const onServer = !import.meta.env.DEV;");
            assert!(
                guarded || in_frame,
                "{name}:{} builds a fake outside a development branch: {}",
                at + 1,
                line.trim()
            );
        }
    }
}

/// Stand-ins that are still shipped, each an open issue. The test prints this
/// list every run and asserts each gap is still really there, so the entry
/// goes stale loudly when the issue is fixed.
const KNOWN_GAPS: &[(&str, &str)] = &[(
    "#513",
    "a spoken notification (decision 1519) is not spoken by the server: `Arrival::Spoken` is only set (notifications/service.rs:703, :755), nothing calls `on_notification_spoken`, and the phone only shows it",
)];

fn known_gap_is_still_open(issue: &str) -> bool {
    match issue {
        // The server only marks the arrival as spoken (notifications/service.rs);
        // nothing outside the machine's own definition reports that a spoken
        // notification was spoken, so no voice path ever speaks one.
        "#513" => !shipped_files("apps/server/src", ".rs")
            .iter()
            .any(|(name, text)| {
                !name.ends_with("/summoning/machine.rs")
                    && text.contains(".on_notification_spoken(")
            }),
        other => panic!("no check for the known gap {other}"),
    }
}

fn known_gaps_are_listed_and_still_open() {
    for (issue, what) in KNOWN_GAPS {
        eprintln!("KNOWN GAP {issue}: {what}");
        assert!(
            known_gap_is_still_open(issue),
            "known gap {issue} is fixed: remove it from KNOWN_GAPS and assert the row"
        );
    }
}

// Not asserted, on purpose:
// - "A notification that arrives spoken is shown on the phone and not spoken
//   (decision 1519)": a KNOWN_GAPS entry (#513), printed on every run.
// - "No push-to-talk pressed / released voice message": belongs to milestone 3.
// - "Glass trial app with generated rows": not part of the release; issue 30.

#[test]
fn no_shipped_program_constructs_a_fake() {
    server_builds_the_real_services();
    approvals_have_no_fakes_file();
    model_instructions_come_from_the_harness();
    sign_in_codes_and_waiting_devices_are_tables();
    desktop_fake_core_is_debug_only();
    desktop_uses_the_microphone_and_speaker();
    desktop_listening_setting_exists();
    phone_has_a_voice_service();
    browser_fakes_are_development_only();
    set_up_uses_mdns_and_the_servers_rooms();
    no_shipped_caller_passes_the_photo_stand_in();
    admin_panel_builds_no_fake_in_production();
    known_gaps_are_listed_and_still_open();
}
