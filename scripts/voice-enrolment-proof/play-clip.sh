#!/usr/bin/env bash
# Plays one clip into the virtual microphone of virtual-mic.sh, waits until it
# has been played, then stays quiet for a while, so the app's recording of it
# ends cleanly (a recording ends 650 ms after the sound drops below -50 dBFS).
#
#   play-clip.sh <clip.wav> [quiet-seconds]    quiet-seconds defaults to 1.5
#
# One clip at a time: this script does not return until the clip and the quiet
# after it are over.
set -euo pipefail

clip="${1:?usage: play-clip.sh <clip.wav> [quiet-seconds]}"
quiet="${2:-1.5}"
[ -f "$clip" ] || { echo "no such clip: $clip" >&2; exit 1; }
pactl list short sources | grep -q heem_proof_mic ||
  { echo "the virtual microphone is not up: bash virtual-mic.sh up" >&2; exit 1; }

echo "[play] $(date +%T.%N | cut -c1-12) $clip"
paplay --device=heem_proof_sink "$clip"
echo "[play] $(date +%T.%N | cut -c1-12) played; quiet for ${quiet}s"
sleep "$quiet"
