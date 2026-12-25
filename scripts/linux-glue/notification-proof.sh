#!/usr/bin/env bash
# Proof for the notification service of the Linux glue: `notify-send` is
# captured, forwarded to a fake server (the core's notification hub), and an
# action sent back reaches the sender (`notify-send` prints `default`). A reply
# reaches an application that offered `inline-reply`.
#
# Each runs under `dbus-run-session`, so it has a session bus of its own and
# never touches the bus of the desktop it is started from.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

for tool in dbus-run-session notify-send cargo; do
    command -v "$tool" >/dev/null || { echo "missing tool: $tool" >&2; exit 1; }
done

# Ubuntu's AppArmor profile for /usr/bin/notify-send does not let it call
# GetCapabilities on a service of its own, and without the answer libnotify
# sends no actions. A copy of the binary is not under that profile.
copy_dir="$(mktemp -d)"
trap 'rm -rf "$copy_dir"' EXIT
cp "$(command -v notify-send)" "$copy_dir/notify-send"
export HEEM_NOTIFY_SEND="$copy_dir/notify-send"

for proof in \
    notify_send_is_forwarded_and_the_action_comes_back \
    a_reply_reaches_the_application_that_offered_it; do
    dbus-run-session -- cargo test \
        --manifest-path "$root/apps/client/src-tauri/Cargo.toml" \
        --lib "linux::notifications::tests::$proof" -- --exact --ignored --nocapture
done
