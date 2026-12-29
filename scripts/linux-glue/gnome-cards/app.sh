#!/usr/bin/env bash
# The real app. Its launcher closes and a timer rings: the card shows at the top
# right and takes no keyboard. While the screen is shared it hides the label of the
# timer. The computer locks and unlocks, which switches the extension off and on:
# the card goes, and comes back in its place. A click stops the ring.
#
# With an older extension in /extension the app brings the files up to date, and
# the main window keeps the cards until the next sign-in.
set -u
. /proof/desktop.sh
. /cards-proofs/common.sh
# common.sh waits in steps of half a second.

was=$(running_version)
# After the shell, which would ask more of it.
python3 /proof/login-manager.py >/tmp/login-manager.log 2>&1 &
unpack
seed 22
start_typing
start
# None at all: an older extension that does not know this GNOME is not loaded.
if [ "$was" != 2 ]; then
  until_true 40 "grep -q 'installed version 2' ~/app.log"
  check "the app brought the extension up to date" "grep -q '\"version\": 2' ~/.local/share/gnome-shell/extensions/$UUID/metadata.json"
  check "GNOME runs what it ran until the next sign-in" "[ \"\$(running_version)\" = \"$was\" ]"
  check "the main window keeps the cards" "grep -q 'the main window has them' ~/app.log"
  cp ~/app.log /tmp/app.log
  finish_proof
fi
# The app opens the launcher, which closes when another window gets the keyboard.
sleep 8
echo "note after the start the keyboard is in: $(focused)"
with_window Typing "w.activate(global.display.get_current_time_roundtrip())"
sleep 1
check "the app lives on with every window closed" "kill -0 $pid && [ \"\$(focused)\" = Typing ]"
check "no card before the ring" "[ -z \"\$(card_place)\" ]"
point_at 200 400
until_true 60 "[ -n \"\$(card_place)\" ]"
sleep 1.5
place=$(card_place)
echo "card: $place, panel $bar high, keyboard: $(focused)"
check "the card is at the top right" "[[ \"$place\" == '908 $bar 372 '*' true true' ]]"
check "the keyboard is where it was" "[ \"\$(focused)\" = Typing ]"
picture ringing

python3 /proof/share-screen.py >/tmp/node 2>/tmp/share.log &
sharing=$!
until_true 25 "[ -s /tmp/node ]"
sleep 3
picture sharing
kill $sharing
sleep 3
picture shared-no-more
# The title of the card, without the rest.
title() { convert "/out/$1.png" -crop 200x26+950+$((bar + 26)) +repage -format '%#' info:; }
check "the card hides the timer's label while the screen is shared" "[ \"\$(title ringing)\" != \"\$(title sharing)\" ]"
check "and shows it again after it" "[ \"\$(title ringing)\" = \"\$(title shared-no-more)\" ]"

# GNOME switches extensions off in the mode of its lock screen.
shell_js "Main.sessionMode.pushMode('unlock-dialog'); 1" >/dev/null
touch /tmp/locked
sleep 2
check "locked: the extension is off and no card shows" "[ -z \"\$(running_version)\$(card_place)\" ]"
rm /tmp/locked
shell_js "Main.sessionMode.popMode('unlock-dialog'); 1" >/dev/null
until_true 12 "[ -n \"\$(card_place)\" ]"
sleep 0.5
echo "after the unlock: $(card_place), keyboard: $(focused)"
check "unlocked: the card is back in its place" "[ \"\$(card_place)\" = \"$place\" ]"
check "and the keyboard is where it was" "[ \"\$(focused)\" = Typing ]"

type_keys 20
sleep 0.6
check "typing goes on" "[ \"\$(typed)\" = 20 ]"
point_at 1100 $((bar + 50))
click
until_true 10 "[ -z \"\$(card_place)\" ]"
check "a click stops the ring, and the window goes" "[ -z \"\$(card_place)\" ] && [ \"\$(rings)\" = 0 ]"
check "the click takes no keyboard" "[ \"\$(focused)\" = Typing ]"
cp ~/app.log /tmp/app.log
finish_proof
