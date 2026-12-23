# Result: proof of "Voice enrolment screens"

Run on pop-os (Pop!_OS 22.04, X11), 23 December 2026. App and server: the
branch `t3/voice-enrolment-proof`, which holds `t3/voice-enrolment-11-phone` at
a5983c65. No product code was changed.

## 1. The four points

| Point | Result |
|---|---|
| (a) records, `enrolment.done` | **Pass, but only in a 740 px wide window**. At 1280 the page is 0 px wide (#622) |
| (b) recognised in a request | **Pass** |
| (c) a guest after the delete | **Pass** |
| (d) the phone on the emulator | **Not run**, the owner's choice: AMD SVM is off in the BIOS, so there is no KVM |

(a), (b) and (c) passed in three full runs in a row. The command:

```
HEEM_VOICE_MODELS=... HEEM_VOICE_RECORDINGS=... \
PROOF_WAKE_PHRASE="hey nova" PROOF_WAKE_OTHER_SPELLING="the last two days" \
PROOF_WINDOW_WIDTH=740 bash scripts/voice-enrolment-proof/in-namespace.sh
```

It exits 1, for the layout clause alone. The lines of the last run:

```
the page Your voice has room beside the groups: failed (Error: the page has no room: {"page":0,"groups":1280,"window":1280})
(a) the person records the sentences and the wake word: ok (10 takes)
(a) the server answered enrolment.done: ok (enrolment.done on the page, 10 recordings and a voiceprint on the server)
(b) the same voice is recognised in a request: ok (recognised a9cc5b57f713ff336da6d7fbe171786b)
(b) another voice is a guest (negative control): ok (guest)
only the new wake word is recorded: ok (15 recordings: the old 10 kept, 5 of the new wake word added)
(c) the person deletes their voice: ok (recordings, voiceprint and recorded_voices are empty)
(c) the same voice is now a guest: ok (guest)
```

What the server sent the room, and its table `summoning_decisions`:

```
(b) voice A   speaker.recognised {"chip":1,"person":"a9cc5b57...","has_photo":false}   row 4   speaker_recognised
(b) voice B   speaker.guest {}                                                        row 10  unrecognised_as_guest
(c) voice A   speaker.guest {}                                                        row 21  unrecognised_as_guest
(c) tables    voice_recordings 0, voiceprints 0, recorded_voices 0
```

### Leaving "Your voice" during a recording (decision 1965)

| Way (desktop, 740 px) | Sheet shows | Then |
|---|---|---|
| Esc | pass | Keep recording: stays, new level events |
| The row Listening | pass | the same |
| The group Sound | pass | the same |
| The search box | pass | the same |
| The launcher, area Lists | pass | Keep recording stays. Stop goes on to Lists |
| The card list | pass | Stop ends the recording and opens the list |

- While the sheet shows, the recording screen stays behind it, but the
  microphone take is halted (`useEnrolment.ts`: `!phase.confirmStop`). Keep
  recording starts that take again.
- Keep recording was not pressed on the card list's sheet.
- Not run: the phone's ways (back link, system back, card list).

## 2. The quiet between clips (decision 1947)

| Measure | Value | Gate |
|---|---|---|
| Level the app reported before each of 15 clips | max -120.0 dBFS | under -50: pass |
| Takes that ended by themselves | 15 of 15, none cut at the limit | pass |
| Take event before the quiet was over | 1.3 to 1.7 s | pass |

**This does not prove the gate in a real room.** The source is digital silence,
and the two clips checked (`ew3`, `es0`) also end in 0.5 s of pure digital
silence. The owner's raw recording, before it was cut (one file of 49 s, frames
of 20 ms measured as the recorder does it):

| Raw recording | Value |
|---|---|
| Quietest 5 % of frames | -56 dBFS |
| Quietest 25 % of frames | -53 dBFS |
| Half of all frames, speech included | under -50.5 dBFS |
| Stretches of 650 ms under -50 dBFS | 10 |

So that room is only 3 to 6 dB under the gate. With a little more noise a take
would run to its limit. One recording from one microphone, so a hint and not a
measurement of the app. It is a point for the owner under decision 1947.

## 3. Pictures

In `scripts/voice-enrolment-proof/result-pictures/`: `before/` (develop at
796ff383) and `after/`, from the real app. The app follows the dark scheme here.

| Place | Before | After |
|---|---|---|
| Set-up, device pane | `desktop-01-device-pane` | `desktop-01-device-pane` (6 dots) |
| Set-up, voice step | does not exist | `desktop-02-setup-step` |
| Assistant area | `desktop-03-assistant-area` | `desktop-03-assistant-area-card-first`, `desktop-14-...-new-wake-word` (740 px) |
| Settings, Voice group, 1280 px (#622) | `desktop-04-settings-voice-group` | `desktop-04-settings-voice-group` |
| Your voice, 1280 px (#622: out of view) | does not exist | `desktop-05-your-voice-at-normal-width` |
| Your voice, 740 px (#622) | does not exist | `desktop-05-your-voice-start` to `desktop-18-deleted` |
| The leave sheets, 740 px (#622) | does not exist | `desktop-leave-*` |

- Everything after `desktop-05-your-voice-at-normal-width` is a 740 px window.
- **Missing:** every `phone-*` picture, before and after, of the settings, the
  set-up, the assistant area and "microphone not allowed".
- The demo gave 44 pictures, of which 22 in the phone layout. They are a
  browser with sample data, neither the app nor the emulator, and are not
  committed. `demo-shots.ts` makes them again.
- `11-sending` was not caught: the page finished at once.

## 4. Product findings

1. **#622, blocks (a) at a normal width.** `SettingsView.tsx:414` uses
   `md:w-64`, which the token theme has no size for. Also on develop.
2. **The area Lists covers the navigation rail at 740 px.** Its title bar and
   rows start at the window's left edge, over the icons. Seen in both runs that
   got there: `desktop-leave-launcher-after-stop`. The cause was not looked for.
3. **The hint names a wake phrase that may not exist.** The assistant area says
   `Tap or say "Hey Heem"` while the assistant wakes on "hey nova".
   `AssistantScreen.tsx:64` and `OverviewScreen.tsx:166` build it from the name.
4. **A stale comment:** `tauriEnrolment.ts` says "Not wired anywhere yet". It
   is wired, and works.

## 5. Script fixed

| Script | What | Why |
|---|---|---|
| `in-namespace.sh` (new) | Runs the proof in its own network, with a private session bus | A real Ollama holds port 11434. It also keeps the app from changing the person's desktop |
| `check-clips.sh` | The length limit counts only for takes; 3.9 s for a wake clip | It refused `request1`, `ow1` and a 3.6 s `ew3`, which are fine |
| `proof-setup.ts` | `PROOF_WAKE_OTHER_SPELLING` | Voice B never says "hey nova" |
| `desktop-proof.sh` | A window manager; Wayland variables unset | The launcher hides without the focus |
| `desktop-drive.ts` | Text is matched without regard to capitals | "What it takes" is styled in capitals |
| `desktop-drive.ts` | A clause for the page's width; `PROOF_WINDOW_WIDTH` | #622 |
| `desktop-drive.ts` | Picture 07 only in the first recording; no spaces in file names | The second recording overwrote it |
| `desktop-drive.ts` | The six leave ways | Decision 1965 |

The first failures of (a) were the harness, not the app: as "root" of the
namespace it could not read the lock state, so it kept the microphone closed.

## 6. The clips

- Voice A: the owner's set (`owner-set`), wake phrase "hey nova".
- Voice B: LibriSpeech reader 1462. `orequest.wav` was in neither set, so `os3`
  took its place. `ow1` does not say the wake phrase: the assistant got the
  second spelling "the last two days", which `ow1` does say.
- So voice B is a real other person, but from another microphone and room than
  voice A. That makes it an easier control than the run sheet asks for.

## 7. Never run

- All of (d): the Android build, the emulator, Open settings, a revoked
  microphone, the phone's ways out.
- A real microphone, real room noise.
- Recording inside the set-up (only "Not now"), "Record again", a second
  assistant, a lost connection, a refused submit or delete.
- The page "Your voice" at a normal desktop width (#622). Done in the second
  run, below.

# Second run: the fixed stack (#622)

23 December 2026, the same machine and clips. `t3/voice-enrolment-11-phone` at
0fca6ab6 is merged into the proof branch (b751d510). No product code was changed.

**Result: pass.** Both runs exit 0, with every clause ok.

| Check | 1280 px | 740 px |
|---|---|---|
| Groups column | **240 px** (first run: 1280) | 740 px, stacked |
| Page "Your voice" | **770 px** (first run: 0) | 740 px, stacked |
| Start | in view, a click lands on it | below the fold; after scrolling a click lands on it |
| (a) `enrolment.done`, 10 recordings, 1 voiceprint | pass | pass |
| (b) recognised; the other voice is a guest | pass | pass |
| (c) a guest after the delete | pass | pass |
| The six leave ways | pass | pass |
| 15 takes end by themselves; quiet before them | pass; max -120.0 dBFS | pass; max -120.0 dBFS |

The app runs in the roomy density, so 240 px is the right width. The compact
density (216 px) was not run.

```
PROOF_WINDOW_WIDTH=1280 (then 740) bash scripts/voice-enrolment-proof/in-namespace.sh

1280: the page Your voice has room beside the groups: ok ({"page":770,"groups":240,"window":1280,"compact":false})
1280: Start is on the page and takes a click: ok ({"page":770,"groups":240,"window":1280,"compact":false,"start":{"scrolled":true,"unscrolled":true}})
1280: (a) the server answered enrolment.done: ok (enrolment.done on the page, 10 recordings and a voiceprint on the server)
1280: (b) the same voice is recognised in a request: ok (recognised 05b73873787f3e7fcea781155a7095f5)
1280: (b) another voice is a guest (negative control): ok (guest)
1280: (c) the same voice is now a guest: ok (guest)
740:  Start is on the page and takes a click: ok ({"page":740,"groups":740,"window":740,"compact":false,"start":{"scrolled":true,"unscrolled":false}})
740:  (a) the server answered enrolment.done: ok (enrolment.done on the page, 10 recordings and a voiceprint on the server)
740:  (b) the same voice is recognised in a request: ok (recognised 0e0f7433447e6ac1d3bb39b58e2c38af)
740:  (b) another voice is a guest (negative control): ok (guest)
740:  (c) the same voice is now a guest: ok (guest)
```

**Pictures**, in `result-pictures/second-run/`: the six that were asked for, and
`your-voice-start-740.png`. The two "before" pictures are one and the same: the
first run's picture of develop at 796ff383. Develop was not built again, because
its settings folder, tokens and UI package have not changed since.

**Product findings**

- No new ones. #622 is fixed.
- Still there: Lists covers the navigation rail at 740 px (at 1280 it is fine),
  and the hint "Hey Heem" built from the assistant's name.

**Script fixed**

| Script | What | Why |
|---|---|---|
| `in-namespace.sh` | Builds the server before it enters the namespace | A first build downloads espeak-ng, and the namespace has no network. The first try stopped there |
| `desktop-drive.ts` | The width clause also wants 240 px, or 216 px compact | The pass rule of #622 |
| `desktop-drive.ts` | A clause that Start can be hit by a click | The same |
| `desktop-drive.ts` | The `enrolment.done` clause counts the voiceprint | It said "and a voiceprint" but counted only the recordings. In the first run the table did hold one |

**Not run:** the phone, (d), which is issue #625; the compact density; a real
microphone and real room noise.

# Third run: the phone on the emulator (#625)

23 December 2026, on the Ubuntu DevBox (KVM), emulator `heem-phone` (Android 16,
API 36). The proof branch with `origin/develop` merged in (the package is fully
in develop), head `cea53caa`. The owner's clips (`owner-set`), wake phrase
"hey nova".

```
HEEM_VOICE_MODELS=... HEEM_VOICE_RECORDINGS=.../owner-set PROOF_WAKE_PHRASE="hey nova" \
SCENARIO=voice-enrolment VARIANT=after APK=<the debug APK of this branch> \
  taskset -c 16-23 unshare -rn bash -c 'ip link set lo up; exec scripts/android-voice-proof.sh'
```

## Point (d): pass

| Clause (`clauses.txt` of the last run) | Result |
|---|---|
| (d) the recording held in round 1 of 4 | ok |
| (d) the recording of 10 takes ends with the page saying the voice is known | ok |
| (d) enrolment.done: the server holds 10 recordings and a voiceprint | ok |
| the set-up step shows | ok |
| the assistant's area shows the card Record your voice | ok |
| the card's Record opens the page Your voice | ok |
| the assistant's area shows the new wake word card | ok |
| the new wake word's recording held in round 1 of 4; only the new wake word is recorded (5 takes) | ok |
| the server holds the old 10 and the new 5 recordings | ok |
| the server holds no voice after the delete | ok |
| screen 4 shows with Open settings | ok |
| Open settings opens the system settings of the app | ok |

`takes.txt`: all 15 takes `ended by itself: yes, tries: 1`. `db-after-enrolment.txt`:
10 `voice_recordings` rows (positions 0 to 9, five sentences and five "hey
nova"), one `recorded_voices` row.

## Leaving during a recording (decision 1965), on the phone

| Way | Shows "Stop recording?" | After it |
|---|---|---|
| Android's back | ok | Keep recording goes on recording: ok |
| The back link "Voice" | ok | Keep recording goes on |
| The notification card list ("Show all notifications", four cards) | ok | Stop ends the recording: ok. **Stop opens the card list: failed.** **Start records again: failed** |

## Product finding

**After Stop on the sheet that the card list raised, the list does not open, and
Start on "Your voice" does nothing until the app is started again.** Five runs
out of five. Steps: page "Your voice", Start; four notifications arrive within
three seconds; press "Show all notifications"; the sheet "Stop recording?"
shows; press Stop. The recording ends and the start page shows, without the
card list (`phone-leave-cards-after-stop`). Start then does nothing
(`phone-leave-cards-start-pressed-after`), also after leaving the page and
coming back. A fresh start of the app heals it. A likely place, not proven:
`App.tsx` keeps `cardListOpen` true, and the settings are only `active` when it
is false. On the desktop the same Stop did open the list.

The earlier finding 3 shows on the phone too: the area says `Tap or say "Hey
Heem"` while the assistant wakes on "hey nova".

## Script fixed

| Script | What | Why |
|---|---|---|
| `phone-enrolment.sh` | Captions are matched in any case | The phone shows "SENTENCE 1 OF 5" and "WHAT IT TAKES" in capitals: no take was found |
| `phone-enrolment.sh` | The clip check may fail on clips the phone does not use | It ended the run on the missing `orequest.wav` |
| `emulator-inject-audio.ts` | `INJECT_FAINT_NOISE`: the quiet between clips is a faint noise | The app opens a microphone again that gives only zeros, and the clip played then was lost |
| `phone-enrolment.sh` | A recording that did not hold is recorded again after a fresh start of the app and the injector, four rounds at most | The emulator's microphone went dead in the middle (a take never ended) or left a gap (a take ended in the middle of its clip, the page then said "1 recording is very quiet"). Seen in four of the nine runs; the last two runs held in round 1 |
| `phone-enrolment.sh` | The page is opened from the bar (All, Settings, Voice, Your voice), after as many backs as it takes | Back from the page went to different places, and one back too many leaves the app |
| `phone-enrolment.sh` | The three ways to leave a recording, with their pictures | Issue #625 asks for them |
| `phone-enrolment.sh` | The app is started afresh after the card list's Stop | The finding above would hide everything after it |
| `phone-enrolment.sh` | The injector's process id is kept in a file and a stopped injector is started again | The emulator ended its call once |

The run needs `unshare -rn` (the machine's own Ollama holds port 11434) and was
pinned to 8 cores with `taskset`: the emulator's software renderer takes many
cores when the app shows a blurred sheet.

## Pictures

20 of the 33 pictures of the last run are in `result-pictures/phone/`; all 33
are in the evidence folder (`pictures/after/`), on the DevBox under
`/workspace/build-cache/ian/visual-evidence/heem-625/phone-after`.

| Place | Picture |
|---|---|
| Set-up: device pane, the voice step | `phone-01-device-pane`, `phone-02-setup-step` |
| Assistant area: the card, the new wake word card | `phone-03-assistant-area-card-first`, `phone-14-assistant-area-card-new-wake-word` |
| Settings: the Voice group, "Your voice" | `phone-04-settings-voice-group`, `phone-05-your-voice-start` |
| Screens 5 and 6: sentence, wake word | `phone-06-take-round1-01` to `-10` (01 and 06 are here) |
| 12 done, 14 recorded | `phone-12-done`, `phone-13-recorded` |
| 15 new wake word | `phone-15-new-wake-word-page`, `phone-16-new-wake-word-take-round1-01` to `-05` |
| 17 delete sheet, 18 deleted | `phone-17-delete-sheet`, `phone-18-deleted` |
| 4 microphone not allowed, Open settings | `phone-20-microphone-not-allowed`, `phone-19-open-settings-opened` |
| Leaving | `phone-leave-system-back-sheet`, `phone-leave-back-link-sheet`, `phone-leave-cards-sheet`, `phone-leave-cards-after-stop`, `phone-leave-cards-start-pressed-after` |

## Never run on the phone

- **The "before" pictures** (`phone-before`). `origin/develop` now holds the
  whole package, so the run sheet's command would give the "after" pictures
  again; a build from before the package is one more cold Android build, on a
  machine that was at a load of 45 to 90 from another project that afternoon.
- Recording inside the set-up step (only "Not now"), "Record again", a second
  assistant, a lost connection, a refused submit or delete.
- Screen 10 ("1 recording is very quiet") was reached once by the emulator's
  gap, not on purpose; "Send anyway" was not pressed.
- A real phone, a real microphone and real room noise; the release build.
