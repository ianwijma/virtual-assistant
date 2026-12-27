#!/usr/bin/env bash
# The real app. Its main window closes and a timer rings: the card shows at the top
# right and takes no keyboard. While the screen is shared it hides the label of the
# timer. A click stops the ring.
#
# With an older extension in /extension the app brings the files up to date, and
# the main window keeps the cards until the next sign-in.
set -u
. /proof/desktop.sh
. /cards-proofs/common.sh
# common.sh waits in steps of half a second.

was=$(running_version)
unpack
seed 26
start_typing
start
if [ "$was" = 1 ]; then
  until_true 40 "grep -q 'installed version 2' ~/app.log"
  check "the app brought the extension up to date" "grep -q '\"version\": 2' ~/.local/share/gnome-shell/extensions/$UUID/metadata.json"
  check "GNOME runs the older one until the next sign-in" "[ \"\$(running_version)\" = 1 ]"
  check "the main window keeps the cards" "grep -q 'the main window has them' ~/app.log"
  cp ~/app.log /tmp/app.log
  finish_proof
fi
until_true 40 "[ \"\$(focused)\" = Heem ]"
sleep 5
with_window Heem "w.delete(global.display.get_current_time_roundtrip())"
sleep 1
with_window Typing "w.activate(global.display.get_current_time_roundtrip())"
sleep 0.5
check "the app lives on without its main window" "kill -0 $pid && [ \"\$(focused)\" = Typing ]"
check "no card before the ring" "[ -z \"\$(card_place)\" ]"
point_at 200 400
until_true 80 "[ -n \"\$(card_place)\" ]"
sleep 1.5
echo "card: $(card_place), panel $bar high, keyboard: $(focused)"
check "the card is at the top right" "[[ \"\$(card_place)\" == '908 $bar 372 '*' true true' ]]"
check "the keyboard is where it was" "[ \"\$(focused)\" = Typing ]"
picture ringing

python3 /proof/share-screen.py >/tmp/node 2>/tmp/share.log &
sharing=$!
until_true 25 "[ -s /tmp/node ]"
sleep 1.5
picture sharing
kill $sharing
sleep 4
picture shared-no-more
# The title of the card, without the rest.
title() { convert "/out/$1.png" -crop 200x26+950+$((bar + 26)) +repage -format '%#' info:; }
check "the card hides the timer's label while the screen is shared" "[ \"\$(title ringing)\" != \"\$(title sharing)\" ]"
check "and shows it again after it" "[ \"\$(title ringing)\" = \"\$(title shared-no-more)\" ]"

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
