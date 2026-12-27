#!/bin/bash
# usage: record.sh GAME_DIR SCENES_DIR OUT_DIR
# Runs every *.scene file through the real game, hidden, and writes one *.steps file each. GAME_DIR is a copy of the game
# with BepInEx, OUT_DIR is created. SF_PROTON names Proton's `proton` script. The plugin's refs/ needs BepInEx.dll and
# the game's UnityEngine.dll.
set -euo pipefail
if [ $# -ne 3 ]; then sed -n '2,5s/^# //p' "$0"; exit 1; fi
here=$(cd "$(dirname "$0")" && pwd)
game=$(realpath "$1") scenes=$(realpath "$2")
mkdir -p "$3"
out=$(realpath "$3")
rm -f "$out/done"
(cd "$here" && dotnet build -c Release -v q)
cp "$here/bin/Release/PhysicsRecorder.dll" "$game/BepInEx/plugins/"
windows_path() { echo "Z:${1//\//\\}"; }
export STEAM_COMPAT_CLIENT_INSTALL_PATH=${SF_STEAM_ROOT:-$HOME/.local/share/Steam} STEAM_COMPAT_DATA_PATH=$game-prefix
export WINEDLLOVERRIDES="winhttp=n,b" WINEDEBUG=-all PROTON_USE_XALIA=0
SF_PHYSICS_SCENES=$(windows_path "$scenes") SF_PHYSICS_OUT=$(windows_path "$out")
export SF_PHYSICS_SCENES SF_PHYSICS_OUT
mkdir -p "$STEAM_COMPAT_DATA_PATH"
cd "$game"
timeout -k 5 300 xvfb-run -a "$SF_PROTON" run "$game/StickFight.exe" -batchmode -nographics > "$out/run.log" 2>&1 < /dev/null || true
[ -e "$out/done" ] || { echo "the game stopped early: see $game/BepInEx/LogOutput.log" >&2; exit 1; }
rm "$game/BepInEx/plugins/PhysicsRecorder.dll" "$out/done"
