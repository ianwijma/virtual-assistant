# Run sheet: proof of "Voice enrolment screens"

For an agent on a Linux desktop (Pop!_OS or Ubuntu, a real session with
PipeWire, Android emulator allowed, one heavy command at a time) that has never
seen this package. Follow it top to bottom. Nothing here is merged: the branch
`t3/voice-enrolment-proof` is for this proof only, with no pull request.

**What the scripts have not done yet.** They were written on another machine
and never run (no app build, no emulator, no browser there). Expect to fix a
selector or a wait. A fix that is needed goes in the report as "script fixed:
what and why"; do not hide it.

## What is proved

The package's "Done when" (docs/implementation-packages.md, "Voice enrolment
screens"), in four points:

| Point | Words of the package | Where |
|---|---|---|
| (a) | On the desktop app with a test server, a person records the wake word and reads the five sentences and the server answers `enrolment.done` | desktop |
| (b) | their voice is then recognised in a request | desktop + the server |
| (c) | after they delete their voice, the same voice is treated as a guest | desktop + the server |
| (d) | the same screens enrol a person on the phone on the emulator, with recorded sound fed to its microphone | emulator |

Plus the pictures of every mounted place, before and after (#606 to #609).

## What is real and what is stubbed

| Part | Real or stubbed | Why |
|---|---|---|
| Desktop app, its core, its recorder, the screens | Real (debug build, no `HEEM_CLIENT_FAKE`) | |
| Phone app on the emulator | Real (debug APK) | |
| Server, its speech models, speaker match, tables | Real | |
| Sound into the desktop | A virtual microphone (PipeWire source) that clips are played into | A person cannot speak the same ten clips the same way each time |
| Sound into the emulator | The emulator's own `injectAudio` (gRPC) | The same, no host audio device needed |
| The AI | Stub (`scripts/stub-ollama.ts`) | No paid call; the answer is not what is proved |
| "Who spoke" in (b) and (c) | A script as a household device, "the room" (`room-device.ts`) | A personal device always takes the signed-in person as the speaker, so only a household device shows recognised or guest. The real tablet app is not part of this package. The server's side (speech engines, speaker match, summoning log) is real. |
| The words of the enrolment clips | Not checked by the server | The server makes the voiceprint from the sound; it does not check the words. So the new-wake-word run reuses the wake-word clips |
| Room noise | Not tested | Between clips both sources carry digital silence. The level gate is checked against that, and the number is reported (decision 1947) |

The old picture scripts (`606-settings-voice.mjs` to `609-phone-assistant.mjs`
and `lib.mjs`) are not here: they faked the core in a browser (`stubEnrolment`,
a guess). The pictures now come from the real apps against the real server.
`demo-shots.ts` is the only picture script that is not the real app, and its
pictures sit in their own folder, `pictures/demo`.

## 1. Preparation

### 1.1 Machine

```
sudo apt-get install -y xvfb sqlite3 ffmpeg pulseaudio-utils webkit2gtk-driver
bash scripts/install-tools.sh --avd      # Rust, bun, Tauri libraries, Android SDK, the emulator phone `heem-phone`
bash scripts/check-tools.sh              # lists what is there
```

- Rust `1.100.1` (pinned in `rust-toolchain.toml`, installed by rustup), bun
  `1.3.9`, Node 22, Java 17, Tauri CLI `2.13.0`. All pinned at the top of
  `scripts/install-tools.sh`.
- `pactl`, `paplay` and `parec` come with `pulseaudio-utils` and work against
  PipeWire's Pulse layer (`pactl info` must say "PipeWire" or "PulseAudio").
- Open a new shell afterwards: `~/.heem-dev-env` sets `ANDROID_HOME` and the
  rest.
- `tauri-driver`, and a `WebKitWebDriver` of the same version as the system
  WebKitGTK (`apt-cache policy libwebkit2gtk-4.1-0`):

  ```
  DIR=$HOME/heem-drivers && mkdir -p "$DIR"
  cargo install tauri-driver --root "$DIR"        # $DIR/bin/tauri-driver
  export TAURI_DRIVER="$DIR/bin/tauri-driver"
  export WEBKIT_WEBDRIVER=/usr/bin/WebKitWebDriver   # from webkit2gtk-driver
  ```

  (`scripts/desktop-screens-proof.sh` explains the same two tools, and a way
  without a system install.)

### 1.2 Checkout

```
git clone git@github.com:ianwijma/virtual-assistant.git heem-proof
cd heem-proof
git checkout t3/voice-enrolment-proof
bun install --frozen-lockfile
```

`git log --oneline -3` shows two merge commits on top of `origin/develop`: the
proof branch holds the microphone setting (#596) and the phone cards.

### 1.3 Voice models and clips

```
cargo run -q -p heem-xtask -- fetch-models --to "$HOME/heem-voice-models"
export HEEM_VOICE_MODELS="$HOME/heem-voice-models"
export HEEM_VOICE_RECORDINGS="$HOME/heem-voice-recordings"   # the clips, section 2
bash scripts/voice-enrolment-proof/check-clips.sh "$HEEM_VOICE_RECORDINGS"
```

Models and clips stay outside the repository (decision 1136).

### 1.4 Builds, one at a time

| Build | Command | Expected time (an estimate, not measured) |
|---|---|---|
| The server | `cargo build -p heem-server` (the proof scripts do it) | 5 to 15 min first time |
| The desktop app, this branch | `cd apps/client && bun run tauri build --debug --no-bundle` | 10 to 25 min first time, 1 to 3 min after |
| The APK, this branch | made by the phone script (below) | 10 to 25 min first time |

Do not start the next build before the one before has ended.

### 1.5 The test server, a person, the sign-in: automatic

Both proof scripts start a fresh server with its own data folder, a mail sink
and the stub AI, run `scripts/proof-setup.ts` (mail account, first admin
"proof admin", household, assistant "Heem", local speech, **wake phrase
"nightfall"**), and sign the app in through its own screens (email code from
the mail sink, device name `proof-desktop` or `proof-phone`). The first admin is
the person who enrols. `PROOF_WAKE_PHRASE=<phrase>` changes the wake phrase
(then the wake clips must say it). The phrase of a run is printed as
`assistant ... wakes on "..."` and is the quoted phrase on the first enrolment
page ("say “nightfall” five times").

## 2. The clips

Recorded once by a person, kept outside the repository, found through
`HEEM_VOICE_RECORDINGS`. The names follow the joined voice test
(`apps/server/tests/joined_voice/README.md`) so one recorded set serves both.

**Format of every clip:** WAV, 16 kHz, mono, signed 16-bit. Convert with
`ffmpeg -i in.flac -ar 16000 -ac 1 -sample_fmt s16 out.wav`. Clear speech, peak
between -12 and -1 dBFS (`check-clips.sh` shows it; a recording that is "very
quiet", below -40 dBFS in its speech, stops the run). Cut each clip to the
speech with about 0.3 s before it and 0.3 s after. A sentence clip is under 9
s, a wake clip under 3.5 s (the app cuts takes at 10 s and 4 s).

| File | What the person says | Who |
|---|---|---|
| `ew1.wav` to `ew5.wav` | The wake phrase, once each (the proof server's is "nightfall"), five clips | Voice A |
| `es0.wav` | The birch canoe slid on the smooth planks. | Voice A |
| `es1.wav` | Glue the sheet to the dark blue background. | Voice A |
| `es2.wav` | It's easy to tell the depth of a well. | Voice A |
| `es3.wav` | These days a chicken leg is a rare dish. | Voice A |
| `es4.wav` | Rice is often served in round bowls. | Voice A |
| `wake.wav` | The wake phrase, once | Voice A |
| `request1.wav` | Any request, for example "What is the weather like today?" | Voice A |
| `ow1.wav` | The wake phrase, once | Voice B, another person |
| `orequest.wav` | Any request, for example "What time is it?" | Voice B |

The sentences are the server's list, `ENROLMENT_SENTENCES` in
`apps/server/src/enrolment/mod.rs` (ids 0 to 4, in this order); the screen
shows each one before it is read.

The same file serves the new wake word of the new-wake-word step
(`ew1.wav` to `ew5.wav` again; the server does not check the words). The
joined voice test's other files (`ow2` to `ow5`, `os0` to `os4`, `request2`,
`stop`) are not needed here.

Voice B must be a different person from voice A, with the same loudness. Look
at the output of `check-clips.sh` before the first run.

## 3. Feeding sound

### 3.1 Desktop: a virtual microphone

`desktop-proof.sh` does this itself and undoes it when it ends. By hand
(`virtual-mic.sh` holds exactly these):

```
bash scripts/voice-enrolment-proof/virtual-mic.sh up       # make it, make it the default input
bash scripts/voice-enrolment-proof/virtual-mic.sh status
bash scripts/voice-enrolment-proof/play-clip.sh "$HEEM_VOICE_RECORDINGS/es0.wav"   # plays it, then 1.5 s of quiet
bash scripts/voice-enrolment-proof/virtual-mic.sh level 3  # the level of the source now, in dBFS
bash scripts/voice-enrolment-proof/virtual-mic.sh down     # undo
```

Underneath:

```
pactl load-module module-null-sink sink_name=heem_proof_sink sink_properties=device.description=HeemProofSink
pactl load-module module-remap-source master=heem_proof_sink.monitor source_name=heem_proof_mic source_properties=device.description=HeemProofMic
pactl set-default-source heem_proof_mic
paplay --device=heem_proof_sink clip.wav
# undo: pactl set-default-source <the earlier one>; pactl unload-module <ids>
```

The app records from the system default input (its microphone picker, on the
page before Start, stays on the default). If a take never starts, check
`pactl get-default-source` says `heem_proof_mic`, and that the picker lists it;
choose it there once if it does.

### 3.2 Emulator: recorded sound into its microphone

The emulator is started by `scripts/android-voice-proof.sh` with `-grpc 8554`.
`scripts/emulator-inject-audio.ts` keeps the emulator's microphone fed with
silence and, whenever the file `$OUT/play-clip` appears and holds the path of a
WAV, plays that clip (an empty file plays the clip named on its command line).
The phone script starts it before the app records and writes the path of each
clip. Nothing else to set up, and no host audio device is used.

## 4. The loudness gate (decisions 1945 and 1947)

The recorder starts a take at the first 20 ms frame louder than **-50 dBFS** and
ends it **650 ms** after the sound stays below that (`crates/bridge/src/enrolment_take.rs`).
Each clip is played alone, then 1.5 s of quiet, so every take must end by itself
before the next clip starts. The run measures it:

- Desktop `quiet-levels.txt`: for each take, the level events (`heem-enrolment:level`)
  the app reported in the quiet before the clip. **Pass:** every line has level
  events and `max` is below -50 dBFS (digital silence shows about -120).
- Desktop `takes.txt`: per take, `take event X ms after the clip started, Y ms
  after play-clip.sh returned`. **Pass:** Y is at most 0 (the take ended inside
  the 1.5 s of quiet), no `cut_at_limit true`, no `NO TAKE EVENT`.
- `quiet-level-idle.txt`: `virtual-mic.sh level 3` before the run, the source
  carries digital silence.
- Phone `takes.txt`: whether each take ended by itself, and the tries it took.
  The phone's levels are not read; the emulator source is digital silence.

Decision 1947: if recordings do not end, **the numbers go back to the owner**
(the gate, the 650 ms and the level); do not change them here.

## 5. Per point

Evidence is in `$EVIDENCE` (`target/voice-enrolment-proof/<run>/evidence`). A
clause line reads `name: ok (note)` or `name: failed (why)` in
`drive-clauses.txt` (desktop) or `clauses.txt` (phone), and in `summary.txt`.

### (a) Desktop: records, `enrolment.done`

```
export TAURI_DRIVER WEBKIT_WEBDRIVER HEEM_VOICE_MODELS HEEM_VOICE_RECORDINGS
bash scripts/voice-enrolment-proof/desktop-proof.sh        # about 15 to 25 min after the builds
```

It builds the server, starts everything, signs the app in, records ten takes
(five sentences, then the wake phrase five times, each with a picture), pauses
once (screens 8 and 9), and checks the server.

Evidence and pass rule:

| Evidence | Text to find | Pass |
|---|---|---|
| `drive-clauses.txt` | `(a) the person records the sentences and the wake word: ok (10 takes)` | yes |
| `drive-clauses.txt` | `(a) the server answered enrolment.done: ok` | yes |
| `enrolment-page-events.json` | an entry `"type": "enrolment.done"` in `bridge`, and no `enrolment.refused` | yes |
| `db-after-enrolment.txt` | 10 `voice_recordings` rows (5 with `sentence_id` 0 to 4, 5 with `wake_word` "nightfall") and a `recorded_voices` row with `voiceprints` 1 | yes |
| `takes.txt`, `quiet-levels.txt` | see section 4 | yes |
| Pictures `06-take-*`, `12-done`, `13-recorded` | the screens of the run | seen |

The server writes no log line for `enrolment.done`; the proof is the message on
the page and the tables.

### (b) A request by the same voice is recognised

Part of the same run, after (a): the room (a household device) hears
`wake.wav` then `request1.wav` (voice A) and then `ow1.wav` then `orequest.wav`
(voice B).

| Evidence | Text to find | Pass |
|---|---|---|
| `drive-clauses.txt` | `(b) the same voice is recognised in a request: ok (recognised <person id>)` | yes |
| `room-same-voice.txt` | a line `speaker.recognised` with `"person"` equal to `person` in `admin.json`, and `[room] result: recognised ...` | yes |
| `room-same-voice-decisions.txt` | a row `speaker_recognised` with that `person_id` | yes |
| `drive-clauses.txt` | `(b) another voice is a guest (negative control): ok (guest)` | yes |
| `room-other-voice.txt`, `...-decisions.txt` | `speaker.guest`, row `unrecognised_as_guest` | yes |

Fail with `result: none`: the server never heard a request. Look at
`logs/server.log`; most likely the wake phrase was not recognised from
`wake.wav` (record it again, or choose another phrase with `PROOF_WAKE_PHRASE`).

### (c) After delete, the same voice is a guest

Same run, after a new wake word was recorded (the run does that between (b) and
(c); see Pictures). The drive presses Delete my voice, then Delete.

| Evidence | Text to find | Pass |
|---|---|---|
| `drive-clauses.txt` | `(c) the person deletes their voice: ok (recordings, voiceprint and recorded_voices are empty)` | yes |
| `db-after-delete.txt` | `voice_recordings 0, voiceprints 0, recorded_voices 0` | yes |
| `enrolment-page-events-after-delete.json` | `enrolment.done` (it answers the delete too), no `enrolment.refused` | yes |
| `drive-clauses.txt` | `(c) the same voice is now a guest: ok (guest)` | yes |
| `room-after-delete.txt`, `...-decisions.txt` | `speaker.guest`, row `unrecognised_as_guest` (or `unrecognised_refused` if guests are off: write which) | yes |

### Leaving "Your voice" during a recording (decision 1965)

Part of the same run, after (c). For each way out the sheet "Stop recording?"
must show, with the recording still behind it. Pictures: `after/desktop-leave-*`.

| Way | Picture |
|---|---|
| Esc | `leave-back-sheet` |
| The row Listening | `leave-row-sheet` |
| The group Sound | `leave-group-sheet` |
| The search box | `leave-search-sheet` |
| The launcher, an area | `leave-launcher-sheet`, `leave-launcher-after-stop` |
| The notification card list | `leave-cards-sheet`, `leave-cards-after-stop` |

**Pass:** all six sheets show, Keep recording goes on recording, Stop goes on to
the destination. The launcher needs `xdotool` and a window manager.

Where a real Ollama holds port 11434, run `in-namespace.sh` in place of
`desktop-proof.sh`. `PROOF_WINDOW_WIDTH=740` runs it in a narrow window, where
the settings' columns stand under each other. The results are in `RESULT.md`.

### (d) Phone on the emulator

```
SCENARIO=voice-enrolment VARIANT=after bash scripts/android-voice-proof.sh   # 25 to 45 min with the first APK build
```

(needs `HEEM_VOICE_MODELS`, `HEEM_VOICE_RECORDINGS`, the AVD `heem-phone`; it has
its own emulator and touches no other.) It pairs the phone, takes the set-up
step ("Not now"), opens the assistant's area, presses the card's Record, starts,
records ten takes with the clips injected, then a new wake word (five more),
deletes the voice, revokes the microphone permission and shows screen 4 with
Open settings.

| Evidence | Text to find | Pass |
|---|---|---|
| `clauses.txt` | `(d) the recording of 10 takes ends with the page saying the voice is known: ok` | yes |
| `clauses.txt` | `(d) enrolment.done: the server holds 10 recordings and a voiceprint: ok` | yes |
| `db-after-enrolment.txt` | 10 `voice_recordings` rows, a `recorded_voices` row | yes |
| `takes.txt` | each line `ended by itself: yes` | yes (tries above 1 are noted) |
| Pictures `phone-12-done`, `phone-13-recorded` | seen | seen |

The page shows "knows your voice now" only after the server answered
`enrolment.done`; the table check is the second proof.

## 6. Pictures

Every picture is `$EVIDENCE/pictures/<folder>/<app>-<name>.png`. The scripts
make the folders. Folders: `after` (this branch), `before` (origin/develop),
`demo` (the screens demo, not the real app).

### 6.1 Before pictures (origin/develop), once

```
git -C ../heem-proof worktree add ../heem-develop origin/develop
cd ../heem-develop && bun install --frozen-lockfile
(cd apps/client && bun run tauri build --debug --no-bundle)                       # the develop desktop app
(cd apps/client && bun run tauri android build --apk --debug --target x86_64 --ci --config '{"version":"0.0.1-dev"}')
cd ../heem-proof
VARIANT=before APP_BINARY=../heem-develop/apps/client/src-tauri/target/debug/heem-client \
  bash scripts/voice-enrolment-proof/desktop-proof.sh
SCENARIO=voice-enrolment VARIANT=before \
  APK=../heem-develop/apps/client/src-tauri/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk \
  bash scripts/android-voice-proof.sh
```

The scripts of this checkout drive the develop apps; the server is this
branch's, which develop's apps work with. Each build is its own heavy command.
When done: `git worktree remove ../heem-develop` after its `node_modules` and
`target` are deleted.

### 6.2 After pictures

The runs of (a) to (d) take them. Then the demo pictures (a browser, light):

```
bun run --filter @heem/screens demo:dev &                                    # port 5201
cd apps/web-admin && bun run e2e:browser && cd ../..                         # Chromium for Playwright, once
cd apps/web-admin && bun ../../scripts/voice-enrolment-proof/demo-shots.ts http://localhost:5201 "<an evidence folder>"
kill %1
```

### 6.3 Before and after of each mounted place

| Place (PR) | Before | After |
|---|---|---|
| Settings, Voice group (#606) | `before/desktop-04-settings-voice-group.png`, `before/phone-04-settings-voice-group.png` | `after/desktop-04-...`, `after/phone-04-...` |
| Settings, page Your voice (#606) | (does not exist) | `after/desktop-05-your-voice-start.png`, `after/phone-05-your-voice-start.png`, then `13-recorded`, `17-delete-sheet`, `18-deleted` |
| Set-up, device pane (#607), dots 5 to 6 | `before/desktop-01-device-pane.png`, `before/phone-01-device-pane.png` | `after/desktop-01-...`, `after/phone-01-...` |
| Set-up, the voice step (#607) | (does not exist) | `after/desktop-02-setup-step.png`, `after/phone-02-setup-step.png` |
| Desktop assistant area (#608) | `before/desktop-03-assistant-area.png` | `after/desktop-03-assistant-area-card-first.png`, `after/desktop-14-assistant-area-card-new-wake-word.png` |
| Phone assistant area (#609) | `before/phone-03-assistant-area.png` | `after/phone-03-assistant-area-card-first.png`, `after/phone-14-assistant-area-card-new-wake-word.png`, `after/phone-20-microphone-not-allowed.png` (screen 4 with Open settings), `after/phone-19-open-settings-opened.png` |

### 6.4 Every screen of the run

The numbers are the screens of the design (docs/design/visual/voice-enrolment.md).

| Screen | Picture (`<app>-` in front, `after/`) | Reached |
|---|---|---|
| 1 start | `05-your-voice-start` | run |
| 2 set-up step | `02-setup-step` | run |
| 3 card, 3b new wake word card | `03-assistant-area-card-first`, `14-assistant-area-card-new-wake-word` | run |
| 4 microphone not allowed | `phone-20-microphone-not-allowed` | phone run |
| 5 sentence | `06-take-01-sentence-1` to `06-take-05-sentence-5`, `07-take-01-while-speaking` (desktop) | run |
| 6 wake word | `06-take-06-wake-word-1` to `06-take-10-wake-word-5` | run |
| 8 paused, 9 stop sheet | `08-paused`, `09-stop-sheet` (desktop) | run |
| 11 sending | `11-sending-or-stuck` only when the page does not finish (it is a few seconds long) | rarely |
| 12 done | `12-done` | run |
| 14 recorded | `13-recorded` | run |
| 15 new wake word | `15-new-wake-word-page`, then `16-new-wake-word-take-01-...` to `-05-...` | run |
| 17 delete sheet, 18 deleted | `17-delete-sheet`, `18-deleted` | run |
| 7, 10, 13a, 13b, 14b, 16, 4b | `pictures/demo/*` only | not reached: one assistant, loud clips, a connection that holds, a delete that works, no "Record again" press, a microphone that exists |

## 7. Known not verified

- The Android build of #609 was never compiled. The first APK build of this
  branch may fail: write the error and the file in the report.
- The leave sheet of #606 (leaving the page while it records) and "Open
  settings" (screen 4, #609) were never run; the phone run presses Open
  settings once and checks the system settings come to the front.
- The set-up step is only pictured and skipped ("Not now"). Recording inside
  the set-up (its Start) is not run.
- The scripts of this folder were never run. The WebDriver selectors (text of
  the buttons, the row "Your voice", "Voice" group, the caption "Sentence 2 of
  5") come from reading the sources.
- `apps/client/src/enrolment/tauriEnrolment.ts` says "Not wired anywhere yet";
  the settings page and the set-up mount it. A page that never records points
  to that.
- A second assistant, "Record again", a lost connection, a refused submit or
  delete, a microphone that is not found, and a very quiet recording are not
  reached by the run; their pictures are the demo's.
- The real room noise and a real microphone are not part of this proof; the
  emulator's microphone is digital silence between clips.
- The household tablet app is not used; the room is a protocol client.
- Wake phrase recognition by the server from `wake.wav` is part of (b): a phrase
  Moonshine does not hear fails (b), and says nothing about enrolment.

## 8. Hand back

When the runs are done (or have stopped on a failure), send one zip:

```
cd target && zip -r voice-enrolment-proof-evidence.zip voice-enrolment-proof \
  -x '*/data/*' -x '*/app-home/*' -x '*/mail/*'
```

Layout inside (older runs of the same name are `...-<date>` folders next to
them):

```
voice-enrolment-proof/
  desktop-after/evidence/    clips-check.txt, run-info.txt, drive-clauses.txt, summary.txt,
                             takes.txt, quiet-levels.txt, quiet-level-idle.txt,
                             enrolment-page-events*.json, db-*.txt, room-*.txt,
                             play-clip.log, server.log, pictures/after/desktop-*.png
  desktop-before/evidence/   pictures/before/desktop-*.png, drive-clauses.txt
  phone-after/evidence/      clauses.txt, summary.txt, takes.txt, db-*.txt, logcat-full.txt,
                             server.log, pictures/after/phone-*.png
  phone-before/evidence/     pictures/before/phone-*.png
  (demo pictures)            <any evidence folder>/pictures/demo/*.png
  desktop-after/logs/, phone-after/logs/   the helpers' logs
```

Do not commit the zip, the clips or the models. Delete `node_modules`,
`target` and the develop worktree afterwards, and leave `git status --short`
empty. In the report: the branch head you ran, each point (a) to (d) as pass or
fail with the clause lines, the numbers of section 4, every script you had to
fix, and what stayed unverified.
