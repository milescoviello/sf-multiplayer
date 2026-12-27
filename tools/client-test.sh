#!/bin/bash
# usage: client-test.sh TEST_DIR LOBBY SECONDS [MAP...]
# Runs a server with two hidden bot clients in LOBBY. TEST_DIR holds sf-server, server.toml (listening on
# 127.0.0.1:1338, with a status page), the control token in `token`, and two installs of the game with the
# player plugins and StickFightGym.dll in c1 and c2. SF_PROTON names Proton's `proton` script.
set -u
if [ $# -lt 3 ]; then sed -n '2,5s/^# //p' "$0"; exit 1; fi
tools=$(cd "$(dirname "$0")" && pwd)
cd "$1" || exit 1
lobby=$2 seconds=$3
shift 3
here=$PWD
status=$(sed -n 's/^http = "\(.*\)"/\1/p' server.toml)
export SF_TEST_PREFIX_ROOT=$here SF_HEADLESS=1 SF_SMOOTH_TRACE=1

clients() {
  for process in /proc/[0-9]*; do
    { tr '\0' '\n' < "$process/environ"; } 2>/dev/null | grep -q "^STEAM_COMPAT_DATA_PATH=$here/prefix-c" && echo "${process#/proc/}"
  done
}
stop() {
  kill $(clients) 2>/dev/null
  sleep 3
  kill -9 $(clients) 2>/dev/null
  kill "$server" 2>/dev/null
  wait "$server" 2>/dev/null
  echo "client processes left: $(clients | wc -l)"
}
say() {
  local body="{\"code\":\"$lobby\",\"command\":\"$1\"}"
  curl -s -X POST -H "X-SF-Token: $(cat token)" -d "$body" "$status/lobbies/command"
  echo
}

if ss -lun | grep -q ":1338 "; then echo "port 1338 is taken"; exit 1; fi
timeout $((seconds + 120)) ./sf-server server.toml > server.log 2>&1 &
server=$!
trap stop EXIT
sleep 2
for number in 1 2; do
  nice -n 15 timeout -k 5 $((seconds + 100)) bash "$tools/sf-test-client.sh" "$here/c$number" $number 127.0.0.1 "$lobby" 1 \
    > "client-$number.log" 2>&1 < /dev/null &
done
for _ in $(seq 60); do
  [ "$(grep -c "joined as" server.log)" -ge 2 ] && break
  sleep 1
done
sleep 8
say /start
timeout $((seconds + 10)) python3 "$tools/drive-bots.py" "$seconds" &
driver=$!
for map in "$@"; do
  sleep $((seconds / ($# + 1)))
  say "/map $map"
done
wait $driver
say /score
curl -s "$status/lobbies"
echo
grep -v "client report" server.log
slot=$(grep -h "Discovered localSlot" c1/BepInEx/LogOutput.log | tail -1 | grep -oE "localSlot=[0-9]" | cut -d= -f2)
python3 "$tools/smoothness.py" c1/BepInEx/smooth-trace.csv c2/BepInEx/smooth-trace.csv "$slot" "$seconds"
