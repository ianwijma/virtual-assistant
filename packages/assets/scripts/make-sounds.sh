#!/usr/bin/env bash
# Makes the plain tones in ../sounds with ffmpeg: sine tones, mono, 48 kHz,
# 16-bit WAV, with a short fade in and out. Run it again to rebuild them.
set -euo pipefail
cd "$(dirname "$0")/../sounds"

# tone NAME FREQ SECONDS: one sine tone.
tone() {
  local name=$1 freq=$2 len=$3
  ffmpeg -y -loglevel error \
    -f lavfi -i "sine=frequency=${freq}:sample_rate=48000:duration=${len}" \
    -af "volume=0.4,afade=t=in:d=0.02,afade=t=out:st=$(printf '%.2f' "$(bc -l <<<"$len - 0.1")"):d=0.1" \
    -ac 1 -c:a pcm_s16le "${name}.wav"
}

# tones NAME LEN FREQ1 FREQ2 ...: tones one after the other, joined.
tones() {
  local name=$1 len=$2
  shift 2
  local i=0 parts=()
  for f in "$@"; do
    tone "part${i}" "$f" "$len"
    parts+=("part${i}.wav")
    i=$((i + 1))
  done
  local list
  list=$(mktemp)
  for p in "${parts[@]}"; do echo "file '$PWD/$p'" >>"$list"; done
  ffmpeg -y -loglevel error -f concat -safe 0 -i "$list" -c copy "${name}.wav"
  rm -f "$list" "${parts[@]}"
}

tones notification 0.15 880 1175 # two rising notes
tones listening 0.12 660 880     # two short rising notes, higher and softer
tones alarm 0.25 880 880 880     # three beats; a timer repeats it while it rings
