#!/usr/bin/env bash
# The extension with a stand-in window of the cards, and what a shared screen looks
# like in PipeWire.
set -u
. /proof/desktop.sh

check "the extension answers with version 2" "[ \"\$(running_version)\" = 2 ]"
start_typing
mkfifo /tmp/cards
python3 /proof/windows.py cards </tmp/cards >/tmp/cards.log 2>&1 &
exec 3>/tmp/cards
heem app.heem.Shell.KeepWindow "Heem notifications" \
  "{'distance_to_top_right': <uint32 0>, 'above': <true>, 'on_every_workspace': <true>, 'takes_keyboard': <false>, 'in_window_lists': <false>}" >/dev/null
point_at 200 400

type_keys 200
sleep 0.5
echo "show 120" >&3
until_true 25 "[ -n \"\$(card_place)\" ]"
sleep 3
echo "card: $(card_place), panel $bar high, keyboard: $(focused), typed $(typed) of 200, focus lost $(wc -c <~/lost-focus) times"
check "the card is at the top right of the screen with the pointer" "[ \"\$(card_place)\" = '908 $bar 372 120 true true' ]"
check "the keyboard is where it was" "[ \"\$(focused)\" = Typing ]"
check "no key was lost while the card came" "[ \"\$(typed)\" = 200 ]"
picture card
echo "show 300" >&3; sleep 1
check "it grows downward" "[ \"\$(card_place)\" = '908 $bar 372 300 true true' ]"

point_at 1100 100
click
sleep 0.7
check "a click reaches the card" "[ -s ~/clicked ]"
check "the click takes no keyboard" "[ \"\$(focused)\" = Typing ]"

with_window Typing "w.make_fullscreen()"
sleep 1.5
check "it stays above a full-screen window" "[ \"\$(top_window)\" = 'Heem notifications' ]"
picture full-screen
echo "in the window switcher: $(shell_js "global.display.get_tab_list(0, null).map(w => w.get_title()).join()")"

echo hide >&3; sleep 0.5
check "it hides" "[ -z \"\$(card_place)\" ]"
point_at 1700 300
echo "show 120" >&3; sleep 1
echo "second screen: $(card_place)"
check "a next one comes on the other screen, where the pointer is now" \
  "[ \"\$(card_place)\" = '1908 0 372 120 true true' ]"
check "the keyboard is still where it was" "[ \"\$(focused)\" = Typing ]"
echo hide >&3

pw-dump >/out/before.json 2>/tmp/pw-dump.log
python3 /proof/share-screen.py >/tmp/node 2>/tmp/share.log &
sharing=$!
until_true 25 "[ -s /tmp/node ]"
sleep 0.5
pw-dump >/out/sharing.json 2>>/tmp/pw-dump.log
kill $sharing; sleep 1
pw-dump >/out/after.json 2>>/tmp/pw-dump.log
streams() { grep -c '"media.class": "Stream/Output/Video"' "/out/$1.json"; }
check "a shared screen shows in PipeWire, and is gone after it" \
  "[ \"\$(streams before) \$(streams sharing) \$(streams after)\" = '0 1 0' ]"
finish_proof
