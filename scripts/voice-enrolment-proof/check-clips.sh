#!/usr/bin/env bash
# Checks the recorded clips of the voice enrolment proof: every file is there,
# is 16 kHz, mono, signed 16-bit WAV, is not too long for its recording, and is
# loud enough but not clipped. It changes nothing.
#
#   check-clips.sh <clips folder>        (the folder HEEM_VOICE_RECORDINGS names)
#
# Exit status 0 when every clip is fine; a warning does not fail the check.
set -uo pipefail

folder="${1:?usage: check-clips.sh <clips folder>}"
failed=0

# name | what the person says
clips=(
  "ew1.wav|the wake phrase (take 1 of 5)"
  "ew2.wav|the wake phrase (take 2 of 5)"
  "ew3.wav|the wake phrase (take 3 of 5)"
  "ew4.wav|the wake phrase (take 4 of 5)"
  "ew5.wav|the wake phrase (take 5 of 5)"
  "es0.wav|The birch canoe slid on the smooth planks."
  "es1.wav|Glue the sheet to the dark blue background."
  "es2.wav|It's easy to tell the depth of a well."
  "es3.wav|These days a chicken leg is a rare dish."
  "es4.wav|Rice is often served in round bowls."
  "wake.wav|the wake phrase, once (before a request)"
  "request1.wav|a request, same voice (for example: What is the weather like today?)"
  "ow1.wav|the wake phrase, once, by ANOTHER person"
  "orequest.wav|a request by that other person"
)

printf '%-14s %-8s %-7s %-9s %-9s %s\n' clip format length peak mean says
for entry in "${clips[@]}"; do
  name="${entry%%|*}"
  says="${entry#*|}"
  file="$folder/$name"
  if [ ! -f "$file" ]; then
    printf '%-14s MISSING  %s\n' "$name" "$says"
    failed=1
    continue
  fi
  format="$(ffprobe -v error -select_streams a:0 -show_entries stream=codec_name,sample_rate,channels -of csv=p=0 "$file")"
  length="$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$file")"
  stats="$(ffmpeg -hide_banner -i "$file" -af volumedetect -f null - 2>&1)"
  peak="$(sed -nE 's/.*max_volume: (-?[0-9.]+) dB.*/\1/p' <<<"$stats")"
  mean="$(sed -nE 's/.*mean_volume: (-?[0-9.]+) dB.*/\1/p' <<<"$stats")"
  note=""
  [ "$format" = "pcm_s16le,16000,1" ] || { note="$note WRONG FORMAT ($format)"; failed=1; }
  # Only the enrolment clips are takes, which the app cuts at 10 s (a sentence)
  # and 4 s (the wake phrase). The others go to the room, which has no such cut.
  limit=15
  case "$name" in es*) limit=9 ;; ew*) limit=3.9 ;; esac
  awk -v l="$length" -v m="$limit" 'BEGIN { exit !(l > m) }' && { note="$note TOO LONG (over ${limit}s)"; failed=1; }
  awk -v p="${peak:--99}" 'BEGIN { exit !(p < -12) }' && note="$note quiet (peak under -12 dB: say it louder or raise it)"
  awk -v p="${peak:--99}" 'BEGIN { exit !(p > -0.5) }' && note="$note clipped (peak over -0.5 dB)"
  printf '%-14s %-8s %-7.2f %-9s %-9s %s%s\n' "$name" "ok" "$length" "${peak:-?} dB" "${mean:-?} dB" "$says" "$note"
done

if [ "$failed" -ne 0 ]; then
  echo "NOT READY: fix what is marked MISSING, WRONG FORMAT or TOO LONG" >&2
  echo "convert with: ffmpeg -i in.flac -ar 16000 -ac 1 -sample_fmt s16 out.wav" >&2
  exit 1
fi
echo "ready: ${#clips[@]} clips"
