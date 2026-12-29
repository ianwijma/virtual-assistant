# Shared by the proofs, which source it. Each runs in a container of its own.
# shellcheck shell=bash disable=SC2034
failed=0
check() { if eval "$2"; then echo "ok   $1"; else echo "FAIL $1"; failed=1; fi; }
# until_true N CONDITION: tries N times, half a second apart.
until_true() { for _ in $(seq "$1"); do eval "$2" && return 0; sleep 0.5; done; return 1; }

data=~/.local/share/app.heem.client
db=$data/device.sqlite
# Never writes: the app has the store open.
ask() { sqlite3 -readonly "$db" "$1" 2>/dev/null; }
rings() { ask 'SELECT count(*) FROM timer_device_rings'; }

unpack() {
  cd ~ && /Heem.AppImage --appimage-extract >/dev/null 2>&1
  app=~/squashfs-root/AppRun
}

# A key and certificate for the stand-in server, and the pin of its key.
make_server_key() {
  mkdir -p /tmp/tls
  openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes \
    -keyout /tmp/tls/key.pem -out /tmp/tls/cert.pem -days 2 -subj /CN=localhost 2>/dev/null
  pin=$(openssl x509 -in /tmp/tls/cert.pem -pubkey -noout |
    openssl pkey -pubin -outform DER | sha256sum | cut -d' ' -f1)
}

# seed SECONDS...: the first start makes the store. Then it gets a signed-in
# device with a kept sign-in, and one timer per argument, due after that many
# seconds. The kept sign-in matters: without it the app does not say which
# device it is, and no timer counts as its own.
seed() {
  $app >~/first.log 2>&1 &
  local first=$!
  until_true 60 "[ -s $db ]" || { echo "no store"; tail ~/first.log; exit 2; }
  sleep 3
  kill $first; wait $first 2>/dev/null; pkill -f squashfs-root; sleep 1
  local now seconds
  now=$(date +%s%3N)
  sqlite3 "$db" "INSERT OR REPLACE INTO signed_in_device VALUES (1,'desk',$now);
    INSERT OR REPLACE INTO signed_in_person (id, person_id) VALUES (1,'p1');
    INSERT OR REPLACE INTO kept_sign_in
      VALUES (1,'wss://127.0.0.1:8443/connection','${pin:-none}','stand-in-credential');" || exit 2
  echo "{\"address\":\"127.0.0.1:8443\",\"pin\":\"${pin:-none}\"}" >$data/server.json
  for seconds in "$@"; do
    sqlite3 "$db" "INSERT INTO timers (timer_id,timer_kind,label,set_on_device_id,
        duration_ms,started_at,next_due_at,timer_state,version)
      VALUES ('t$seconds','timer','Pasta','desk',
        $((seconds * 1000)),$now,$((now + seconds * 1000)),'running',1);" || exit 2
  done
}

start() { $app >~/app.log 2>&1 & pid=$!; }

# finish NAME: keeps the app's log and says how it went.
finish() {
  cp ~/app.log "/out/$1.log"
  kill "$pid"
  [ $failed = 0 ] && echo "ALL OK: $1"
  exit $failed
}

# For X11: whether the window of the cards is shown.
card() { xwininfo -root -tree | grep '"Heem notifications"' | awk '{print $1}' | head -1; }
shown() { [ -n "$(card)" ] && xwininfo -id "$(card)" | grep -q IsViewable; }

# Reads a picture and says whether a point inside the first card is white. The
# full-screen window of the proofs is black.
card_in_picture() {
  convert - -format '%[pixel:p{1100,75}]' info: |
    grep -qE 'white|255,255,255|gray\(255|graya\(255'
}
