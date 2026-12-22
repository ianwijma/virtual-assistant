#!/usr/bin/env bash
# A virtual microphone for the voice enrolment proof, on PipeWire (with its
# Pulse layer) or PulseAudio. Clips played into it (play-clip.sh) are what the
# desktop app hears as its microphone.
#
#   virtual-mic.sh up          make the source "heem_proof_mic" and make it the
#                              default input
#   virtual-mic.sh down        take it away, give back the earlier default input
#   virtual-mic.sh status      say whether it is up
#   virtual-mic.sh level [s]   record s seconds (default 3) of what the source
#                              carries now and print its level in dBFS; this is
#                              "the level of the quiet" the run sheet asks for
#
# The source is a monitor of a sink that nothing plays on: between clips it
# carries digital silence. Nothing here touches a real microphone.
set -euo pipefail

STATE="${HEEM_PROOF_MIC_STATE:-${XDG_RUNTIME_DIR:-/tmp}/heem-proof-mic.state}"
SINK=heem_proof_sink
SOURCE=heem_proof_mic

case "${1:-status}" in
  up)
    if [ -e "$STATE" ]; then
      echo "already up (state in $STATE); run: $0 down" >&2
      exit 1
    fi
    old_source="$(pactl get-default-source)"
    sink_module="$(pactl load-module module-null-sink "sink_name=$SINK" "sink_properties=device.description=HeemProofSink")"
    source_module="$(pactl load-module module-remap-source "master=$SINK.monitor" "source_name=$SOURCE" "source_properties=device.description=HeemProofMic")"
    pactl set-default-source "$SOURCE"
    printf '%s %s %s\n' "$old_source" "$sink_module" "$source_module" >"$STATE"
    echo "up: default input is now $SOURCE (earlier default: $old_source)"
    ;;
  down)
    if [ ! -e "$STATE" ]; then
      echo "not up (no $STATE)"
      exit 0
    fi
    read -r old_source sink_module source_module <"$STATE"
    # The earlier default first, so no app is left on a source that goes away.
    pactl set-default-source "$old_source" || true
    pactl unload-module "$source_module" || true
    pactl unload-module "$sink_module" || true
    rm -f "$STATE"
    echo "down: default input is $old_source again"
    ;;
  status)
    if [ -e "$STATE" ]; then
      echo "up ($(cat "$STATE")); default input: $(pactl get-default-source)"
    else
      echo "down; default input: $(pactl get-default-source)"
    fi
    ;;
  level)
    seconds="${2:-3}"
    bytes=$((seconds * 16000 * 2))
    # parec is cut off by head, which pipefail would call a failure.
    set +o pipefail
    parec -d "$SOURCE" --rate=16000 --channels=1 --format=s16le --raw |
      head -c "$bytes" |
      ffmpeg -hide_banner -f s16le -ar 16000 -ac 1 -i - -af volumedetect -f null - 2>&1 |
      grep -E "mean_volume|max_volume" |
      sed 's/^.*\] /[level] /'
    echo "(-91 dB or no line: digital silence, the level is below the floor)"
    ;;
  *)
    echo "usage: $0 up | down | status | level [seconds]" >&2
    exit 2
    ;;
esac
