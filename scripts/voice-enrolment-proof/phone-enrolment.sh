#!/usr/bin/env bash
# The phone part of the voice enrolment proof. NOT run on its own: it is read by
# scripts/android-voice-proof.sh when SCENARIO=voice-enrolment (RUNSHEET.md has
# the command), after the phone is paired, and uses that script's helpers (adb,
# shot, ui_dump, tap_text, has_text, wait_for, db, clause, open_all_sheet,
# tap_tile, ensure_app ...).
#
# VARIANT=after (default): enrols on the emulator with the clips fed to its
#   microphone (the emulator's own gRPC injectAudio, scripts/emulator-inject-audio.ts),
#   point (d) of the package's "Done when", and takes the pictures of the places.
# VARIANT=before: a develop APK; only the pictures of the places.
#
# Stubbed: the AI (the stub of android-voice-proof.sh). The emulator's own
# microphone is replaced by what the injector sends: digital silence between the
# clips, so the real quiet of a room is NOT tested on the phone.
set -euo pipefail

VARIANT="${VARIANT:-after}"
PICTURES="$EVIDENCE/pictures/$VARIANT"
CLIPS="${HEEM_VOICE_RECORDINGS:-}"
WAKE_NEW="${NEW_WAKE_PHRASE:-daybreak}"
INJECTOR=""

# 0 when the screen has text that matches the pattern (a part of a sentence is enough).
mentions() {
  # Without regard to capitals: the page styles its captions in capitals.
  ui_dump && grep -qiE "text=\"[^\"]*($1)" "$UI_XML"
}

note_take() { echo "$*" | tee -a "$EVIDENCE/takes.txt" >&2; }

# Press a button by its text; a missing button is a failed clause, not the end of the run.
press() { # text [bar|notbar|any]
  tap_text "$1" "${2:-any}" || clause "press '$1'" failed
}

pic() { # name: the picture of this moment
  mkdir -p "$PICTURES"
  adb exec-out screencap -p >"$PICTURES/phone-$1.png"
}

# The injector's process id is kept in a file: the takes are recorded in a
# subshell, which may have to start the injector again.
INJECTOR_PID="$OUT/injector.pid"
injector_alive() { [ -f "$INJECTOR_PID" ] && kill -0 "$(cat "$INJECTOR_PID")" 2>/dev/null; }

stop_injector() {
  if injector_alive; then
    kill -TERM "$(cat "$INJECTOR_PID")" 2>/dev/null || true # a proper end hands the microphone back
    sleep 2
  fi
  rm -f "$INJECTOR_PID"
}

# The injector feeds silence from now on and plays a clip whenever $PLAY_CLIP
# holds its path. It runs before the app listens: that is what makes the
# emulator deliver the clips (see the header of emulator-inject-audio.ts).
start_injector() {
  rm -f "$PLAY_CLIP"
  (cd "$REPO" && INJECT_FAINT_NOISE=16 exec bun scripts/emulator-inject-audio.ts "$CLIPS/ew1.wav" "$GRPC_PORT" "$PLAY_CLIP") >>"$LOG/microphone.log" 2>&1 &
  echo "$!" >"$INJECTOR_PID"
  sleep 3
  injector_alive || { echo "the microphone injector failed: see $LOG/microphone.log" >&2; return 1; }
}
# The emulator sometimes ends the injector's call: start it again then.
ensure_injector() {
  if ! injector_alive; then
    note_take "the injector had stopped: started again"
    start_injector || true
  fi
}

# Bring the app to a screen with the bar. Settings has no bar, and a page
# inside it takes a back of its own; one back too many leaves the app, so the
# screen is looked at before each.
to_bar() {
  adb shell input keyevent KEYCODE_WAKEUP
  for _ in 1 2 3 4; do
    if ! front_has app.heem.client; then
      adb shell am start -n app.heem.client/.MainActivity
      sleep 8
    fi
    if has_text All bar; then return 0; fi
    adb shell input keyevent 4
    sleep 3
  done
  has_text All bar
}

# Open the page Your voice from the bar: All, Settings, the group Voice, the row.
open_your_voice() { # [picture of the Voice list]
  to_bar
  open_all_sheet && tap_tile Settings || return 1
  wait_for 60 "Settings to load" 'has_text "Settings groups" any' || return 1
  tap_text Voice any || return 1
  wait_for 30 "the Voice list" 'has_text "Your voice*" any' || return 1
  sleep 1
  if [ -n "${1:-}" ]; then pic "$1"; fi
  tap_text "Your voice*" any || return 1
  wait_for 40 "the page Your voice" 'has_text Start any || has_text "Delete my voice*" any' || return 1
  sleep 1
}

# The caption of the take the page asks for ("Sentence 2 of 5", "Wake word · 3 of 5"), or nothing.
caption_now() {
  ui_dump || return 0
  # The phone shows it in capitals ("SENTENCE 1 OF 5"): any case is taken.
  grep -oiE 'text="[^"]*(sentence|wake word)[^"]*[0-9] of [0-9]"' "$UI_XML" | head -n 1 | sed -E 's/^text="//; s/"$//' || true
}

clip_for() { # caption -> the clip file name
  local number
  number="$(grep -oiE '[0-9] of' <<<"$1" | head -n 1 | cut -d' ' -f1)"
  case "${1,,}" in
    sentence*) echo "es$((number - 1)).wav" ;;
    *) echo "ew$number.wav" ;;
  esac
}

# Records every take the page asks for, one clip at a time. Prints how many
# takes it recorded. A take that does not end gets its clip again, twice at most
# (the emulator's microphone is moody), and every try is noted in takes.txt.
record_takes() { # picture prefix; prints the number of takes (the notes go to stderr)
  local prefix="$1" count=0 caption clip try ended
  for _ in $(seq 90); do
    caption="$(caption_now)"
    if [ -z "$caption" ]; then
      # No prompt: the recording is over (the page is sending or done), or it is still switching.
      if mentions "knows your voice now|Saving your voice|very quiet"; then break; fi
      sleep 1
      continue
    fi
    count=$((count + 1))
    clip="$(clip_for "$caption")"
    pic "$prefix-$(printf '%02d' "$count")"
    sleep 2 # the take is armed once the caption shows; give it a moment
    ended=no
    for try in 1 2; do
      ensure_injector
      printf '%s' "$CLIPS/$clip" >"$PLAY_CLIP"
      wait_for 60 "the clip $clip to be played" '[ ! -e "$PLAY_CLIP" ]' || true
      if wait_for 25 "the take of '$caption' to end" '[ "$(caption_now)" != "'"$caption"'" ]'; then
        ended=yes
        break
      fi
      note_take "take '$caption' did not end after $clip (try $try)"
    done
    note_take "take $count '$caption': clip $clip, ended by itself: $ended, tries: $try"
    [ "$ended" = yes ] || break
  done
  echo "$count"
}

# Records a whole run of takes, on the page that shows Start. The emulator's
# microphone is moody (see play_clip_until_heard in android-voice-proof.sh):
# it may go dead in the middle, so a take never ends, or leave a gap, so a take
# ends in the middle of its clip and the page calls the next one very quiet
# (screen 10). Such a round is pictured and noted, the app and the injector are
# started afresh, the page is opened again and the run is recorded again: four
# rounds at most. Sets `taken` and `round`.
record_rounds() { # picture prefix, takes expected, how to open the page again
  local prefix="$1" expected="$2" open_again="$3"
  for round in 1 2 3 4; do
    note_take "round $round"
    ensure_injector
    press Start
    taken="$(record_takes "$prefix-round$round" || true)"
    if [ "$taken" = "$expected" ] && ! mentions "very quiet"; then return 0; fi
    sleep 2
    pic "$prefix-round$round-did-not-hold"
    note_take "round $round did not hold: $taken takes of $expected, the page says very quiet: $(mentions "very quiet" && echo yes || echo no)"
    if [ "$round" = 4 ]; then return 1; fi
    stop_injector
    adb shell am force-stop app.heem.client
    start_injector || true
    adb shell am start -n app.heem.client/.MainActivity
    wait_for 90 "the app to be back" 'has_text All bar' || true
    sleep 3
    "$open_again" || note_take "the page did not open again"
  done
}

# The new wake word's page, from its card in the assistant's area.
open_new_wake_word() {
  to_bar || return 1
  tap_text Assistant bar || tap_text Heem bar || return 1
  wait_for 40 "the new wake word card" 'has_text "Heem has a new wake word*" any' || return 1
  tap_text Record any || return 1
  wait_for 40 "the page" 'has_text Start any' || return 1
}

# A way to leave was just taken: the sheet "Stop recording?" must show, with the
# recording still behind it.
leave_sheet() { # the way, picture name
  if wait_for 15 "the sheet Stop recording?" 'has_text "Stop recording?" any'; then
    sleep 1
    pic "$2"
    clause "leave: $1 shows Stop recording?" ok
  else
    pic "$2"
    clause "leave: $1 shows Stop recording?" failed
  fi
}

voice_enrolment() {
  CLAUSES="$EVIDENCE/clauses.txt"
  : >"$CLAUSES"
  mkdir -p "$PICTURES"
  SCREEN_H="$(adb shell wm size | tr -d '\r' | grep -oE '[0-9]+x[0-9]+$' | tail -n 1 | cut -dx -f2)"
  adb shell input keyevent KEYCODE_WAKEUP
  if [ -f "$EVIDENCE/pair-3-device-name.png" ]; then
    cp "$EVIDENCE/pair-3-device-name.png" "$PICTURES/phone-01-device-pane.png"
  fi

  if [ "$VARIANT" = before ]; then
    say "before: the places as they are on develop"
    ensure_app
    sleep 3
    if tap_text Assistant bar || tap_text Heem bar; then sleep 6; pic 03-assistant-area; fi
    if open_all_sheet && tap_tile Settings; then
      wait_for 60 "Settings to load" 'has_text "Settings groups" any' || true
      if tap_text Voice any; then sleep 2; pic 04-settings-voice-group; fi
    fi
    clause "before pictures taken" ok
    return 0
  fi

  [ -n "$CLIPS" ] && [ -d "$CLIPS" ] || { echo "set HEEM_VOICE_RECORDINGS to the folder with the clips" >&2; return 1; }
  # The check also wants the clips of the desktop's points (b) and (c); the phone
  # only needs the ten takes, so a clip set without the others still runs.
  bash "$REPO/scripts/voice-enrolment-proof/check-clips.sh" "$CLIPS" | tee "$EVIDENCE/clips-check.txt" || true
  for clip in es0 es1 es2 es3 es4 ew1 ew2 ew3 ew4 ew5; do
    grep -qE "^$clip\.wav +ok " "$EVIDENCE/clips-check.txt" || { echo "the clip $clip.wav is missing or not right: see $EVIDENCE/clips-check.txt" >&2; return 1; }
  done

  say "the set-up step (#607)"
  if wait_for 90 "the set-up step" 'has_text "Teach*" any'; then
    pic 02-setup-step
    clause "the set-up step shows" ok
    press "Not now"
    sleep 6
  else
    clause "the set-up step shows" failed
  fi

  say "the assistant's area and its card (#609)"
  ensure_app
  if tap_text Assistant bar || tap_text Heem bar; then
    if wait_for 40 "the card" 'has_text "Record your voice" any'; then
      sleep 2
      pic 03-assistant-area-card-first
      clause "the assistant's area shows the card Record your voice" ok
    else
      pic 03-assistant-area-card-first
      clause "the assistant's area shows the card Record your voice" failed
    fi
  else
    clause "the assistant's area opens" failed
  fi

  say "the card opens the page Your voice; the Voice list before"
  start_injector
  tap_text Record any || true
  wait_for 40 "the page Your voice" 'mentions "what it takes"' || true
  pic 05-your-voice-start
  clause "the card's Record opens the page Your voice" "$(has_text Start any && echo ok || echo failed)"
  open_your_voice 04-settings-voice-group || clause "the page Your voice opens from Settings" failed

  say "leaving during a recording (decision 1965): each way asks Stop recording? first"
  press Start
  if wait_for 40 "the first take" '[ -n "$(caption_now)" ]'; then
    adb shell input keyevent 4 # Android's own back
    leave_sheet "system back" leave-system-back-sheet
    press "Keep recording"
    sleep 2
    clause "leave: Keep recording goes on recording" "$(! has_text "Stop recording?" any && [ -n "$(caption_now)" ] && echo ok || echo failed)"
    tap_text Voice any || true # the back link at the top: the last "Voice" of the page
    leave_sheet "the back link Voice" leave-back-link-sheet
    press "Keep recording"
    sleep 2
    # The card list opens from four cards on, and a card stays 8 s.
    local senders=()
    for _ in 1 2 3 4; do curl -s -X POST "http://127.0.0.1:$STUB_PORT/arm" >/dev/null || true; done
    for i in 1 2 3 4; do
      (cd "$REPO" && bun scripts/proof-second-device.ts "$HTTPS_PORT" "$ADMIN_FILE" notify "send me notification $i" >>"$EVIDENCE/second-device-notify.txt" 2>&1 || true) &
      senders+=("$!")
      sleep 0.7
    done
    TAP_WAIT=30 tap_text "Show all notifications" any || true
    leave_sheet "the notification card list" leave-cards-sheet
    press Stop
    sleep 1
    pic leave-cards-after-stop # at once: the cards go by themselves after 8 s
    ui_dump && cp "$UI_XML" "$EVIDENCE/ui-leave-cards-after-stop.xml"
    clause "leave: Stop opens the card list" "$(grep -q 'text="Show less"' "$EVIDENCE/ui-leave-cards-after-stop.xml" && echo ok || echo "failed (no open list: see phone-leave-cards-after-stop)")"
    sleep 2
    clause "leave: Stop ends the recording" "$(! has_text "Stop recording?" any && [ -z "$(caption_now)" ] && echo ok || echo "failed (the take still shows)")"
    wait "${senders[@]}" 2>/dev/null || true
    sleep 10 # the cards go by themselves
  else
    clause "leave: a recording to leave" failed
  fi
  # Back to the start of the page Your voice, by its own way. The app is started
  # afresh first: after Stop on the card list's sheet the list does not open
  # and Start on the page does nothing any more (a finding of the first runs),
  # which would hide everything after it.
  ui_dump && cp "$UI_XML" "$EVIDENCE/ui-after-leave-cards.xml"
  tap_text Start any || true
  sleep 5
  pic leave-cards-start-pressed-after
  clause "leave: after Stop on the card list's sheet, Start records again" "$([ -n "$(caption_now)" ] && echo ok || echo "failed (Start does nothing: see phone-leave-cards-start-pressed-after)")"
  adb shell am force-stop app.heem.client
  adb shell am start -n app.heem.client/.MainActivity
  wait_for 90 "the app to be back" 'has_text All bar' || true
  sleep 3
  open_your_voice || clause "the page Your voice opens after the restart" failed

  say "(d) the recording: five sentences and the wake word, clips fed to the microphone"
  : >"$EVIDENCE/takes.txt"
  record_rounds 06-take 10 open_your_voice || true
  clause "(d) the recording held in round $round of 4" "$([ "$taken" = 10 ] && echo ok || echo failed)"
  if wait_for 90 "the page says the voice is known" 'mentions "knows your voice now"'; then
    pic 12-done
    clause "(d) the recording of $taken takes ends with the page saying the voice is known" "$([ "$taken" = 10 ] && echo ok || echo "failed ($taken takes)")"
  else
    pic 11-sending-or-stuck
    clause "(d) the page says the voice is known" failed
  fi
  press Done
  sleep 3
  pic 13-recorded
  recordings="$(db "select count(*) from voice_recordings")"
  db -header -column "select person_id, recording_position, wake_word, sentence_id, length(audio_frames) as bytes from voice_recordings order by recording_position" >"$EVIDENCE/db-after-enrolment.txt"
  db -header -column "select * from recorded_voices" >>"$EVIDENCE/db-after-enrolment.txt"
  clause "(d) enrolment.done: the server holds 10 recordings and a voiceprint" "$([ "$recordings" = 10 ] && [ "$(db "select count(*) from voiceprints")" = 1 ] && echo ok || echo "failed ($recordings recordings)")"

  say "a new wake word: its card and page (#609, #606)"
  bun "$REPO/scripts/voice-enrolment-proof/add-wake-word.ts" "$HTTPS_PORT" "$ADMIN_FILE" "$WAKE_NEW" | tee "$EVIDENCE/add-wake-word.txt"
  to_bar || true
  tap_text Assistant bar || tap_text Heem bar || true
  if wait_for 40 "the new wake word card" 'has_text "Heem has a new wake word*" any'; then
    sleep 2
    pic 14-assistant-area-card-new-wake-word
    clause "the assistant's area shows the new wake word card" ok
  else
    pic 14-assistant-area-card-new-wake-word
    clause "the assistant's area shows the new wake word card" failed
  fi
  tap_text Record any || true
  wait_for 40 "the page" 'has_text "Start" any' || true
  pic 15-new-wake-word-page
  record_rounds 16-new-wake-word-take 5 open_new_wake_word || true
  clause "the new wake word's recording held in round $round of 4" "$([ "$taken" = 5 ] && echo ok || echo failed)"
  clause "only the new wake word is recorded (5 takes)" "$([ "$taken" = 5 ] && echo ok || echo "failed ($taken takes)")"
  wait_for 90 "the page says the voice is known" 'mentions "knows your voice now"' || true
  press Done
  sleep 3
  clause "the server holds the old 10 and the new 5 recordings" "$([ "$(db "select count(*) from voice_recordings")" = 15 ] && echo ok || echo failed)"

  say "delete the voice (#606)"
  if tap_text "Delete my voice*" any; then
    wait_for 20 "the sheet" 'has_text "Delete your voice?" any' || true
    sleep 1
    pic 17-delete-sheet
    press Delete
    wait_for 20 "the banner" 'has_text "Your voice is deleted." any' || true
    pic 18-deleted
    wait_for 20 "the server to forget the voice" '[ "$(db "select count(*) from voice_recordings")" = 0 ]' || true
    clause "the server holds no voice after the delete" "$([ "$(db "select count(*) from voice_recordings")" = 0 ] && [ "$(db "select count(*) from voiceprints")" = 0 ] && [ "$(db "select count(*) from recorded_voices")" = 0 ] && echo ok || echo failed)"
  else
    clause "the page offers Delete my voice" failed
  fi
  stop_injector

  say "screen 4: the microphone is not allowed, and Open settings (#609)"
  adb shell pm revoke app.heem.client android.permission.RECORD_AUDIO || true
  sleep 2
  adb shell am start -n app.heem.client/.MainActivity
  sleep 8
  to_bar || true
  tap_text Assistant bar || tap_text Heem bar || true
  sleep 3
  tap_text Record any || true
  wait_for 30 "the page" 'has_text "Start" any' || true
  press Start
  if wait_for 30 "screen 4" 'has_text "Allow the microphone" any'; then
    pic 20-microphone-not-allowed
    clause "screen 4 shows with Open settings" "$(has_text 'Open settings' any && echo ok || echo failed)"
    tap_text "Open settings" any || true
    sleep 4
    pic 19-open-settings-opened
    clause "Open settings opens the system settings of the app" "$(front_has com.android.settings && echo ok || echo failed)"
  else
    pic 20-microphone-not-allowed
    clause "screen 4 shows" failed
  fi
  adb shell pm grant app.heem.client android.permission.RECORD_AUDIO || true

  adb logcat -d >"$EVIDENCE/logcat-full.txt" || true
  strip_ansi "$LOG/server.log" >"$EVIDENCE/server.log" || true
  say "summary"
  tee "$EVIDENCE/summary.txt" <"$CLAUSES"
  echo "evidence: $EVIDENCE"
  if grep -q ': failed' "$CLAUSES"; then
    echo "the phone enrolment proof has failed clauses" >&2
    return 1
  fi
}
