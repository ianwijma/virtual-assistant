# Joined release path

One run of the last check of milestone 3: a real server on an empty data
folder, the real desktop app and the real tablet app. `run.sh` starts
everything, prints one line per point and removes what it made. It is run by
hand, not by CI.

## What it proves

| Point | What must happen | Part |
|---|---|---|
| 1 | Text copied on the desktop is found in the launcher and sent to a second desktop app, which says it arrived | desktop |
| 2 | A mail to the mail server shows as a notification card on the desktop | desktop |
| 3 | A wallpaper assigned to the household tablet shows | tablet |
| 4 | An alarm set by a request shows in the tablet's glance bars | tablet |
| 5 | "Open the settings", said to the desktop, opens the settings | desktop |
| 6 | A card with inputs is shown in Chat, saved, and the model gets what was entered | desktop |

A point that did not run is `NOT RUN`, never `PASS`. A `FAIL` gives exit
status 1. The last line says whether all six points ran.

## What stands in

Only in the test. The server, both apps, the mail server (GreenMail, over
TLS) and the speech models are real.

| Real part | Stand-in |
|---|---|
| The language model | `scripts/stub-openrouter.ts` |
| The person's voice | A synthetic clip, played into a null sink that is the app's microphone. `OPEN_SETTINGS_WAV=<file>` plays your own recording |
| The sign-in mail | `scripts/proof-mail-sink.ts` |
| The admin's set-up and settings | Done by script over the real connection, not in the panel |

So point 5 proves speech, transcript, tool offer, command and window. It
does not prove that a real model picks the tool.

The keys and test accounts of your shell are unset first. No real mailbox is
used. During a run the server listens on every interface and announces itself
on the local network.

## Build first

From the root of the repository:

```
just install
bun run --filter @heem/figure-view wasm:build
cargo build -p heem-server
(cd apps/client && bun run tauri build --debug --no-bundle)
```

## Run it

On a machine without an Android emulator (points 1, 2, 5 and 6):

```
PART=desktop \
TAURI_DRIVER=$HOME/heem-drivers/bin/tauri-driver \
WEBKIT_WEBDRIVER=$HOME/heem-drivers/root/usr/bin/WebKitWebDriver \
WINDOW_MANAGER_ROOT=$HOME/heem-drivers/wm \
bash apps/server/tests/joined_release/run.sh
```

On the DevBox, which runs no desktop WebDriver (points 3 and 4):

```
PART=tablet bash apps/server/tests/joined_release/run.sh
```

On a machine with both the desktop tools and an Android emulator (all six
points on one server):

```
JOINED_TOOLS=<folder> bash apps/server/tests/joined_release/run.sh
```

`JOINED_TOOLS` is the folder that `../joined_screens/run.sh` describes. The
script builds the APK itself, unless `APK=<path>` is given.

## The emulator

| `ANDROID_SERIAL` | What the tablet part uses |
|---|---|
| Unset | An emulator of its own, on a free port, from the AVD `heem-joined-release`. Only that one is wiped and stopped |
| Set | The running emulator it names. It is left running; the app is uninstalled from it |

Other running emulators are not touched. The script never wipes or deletes an
AVD it did not make.

## Tools needed

| For | Tools |
|---|---|
| Always | bun, curl, setsid |
| Desktop part | openssl, podman, ffmpeg (with flite), Xvfb, xdotool, xclip, pactl and paplay with a running PulseAudio or PipeWire, dbus-run-session, tauri-driver, WebKitWebDriver (the version of the system's WebKitGTK), openbox |
| Tablet part | adb, emulator, ffmpeg, od; the Android SDK (`ANDROID_HOME`) and cargo to build the APK; the AVD `heem-phone` when `heem-joined-release` is missing |

The script checks at the start and names what is missing. Speech models are
taken from `~/.cache/heem-voice-models`, or `HEEM_VOICE_MODELS`.
`MAILSERVER_STORAGE=<folder under /tmp>` keeps the mail server's image
between runs.

## Evidence

`target/joined-release/<run>/evidence/`:

| File | Holds |
|---|---|
| `result.txt` | The table |
| `point-1-first.png`, `point-1-second.png` | The sent notice and the arrival notice |
| `point-<n>.png` | The app when point `n` ended |
| `tablet-failed-<n>.png`, `tablet-failed-<n>-ui.xml` | The tablet when a step failed |
| `*.log` | The server, the apps and the stand-ins |
| `model-requests.jsonl` | What the stand-in was asked |
