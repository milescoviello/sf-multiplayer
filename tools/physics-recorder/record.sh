#!/bin/bash
# usage: record.sh GAME_DIR SCENES_DIR OUT_DIR
# Runs every *.scene file through the real game, hidden, and writes one *.steps file each. GAME_DIR is a copy of the game
# with BepInEx, OUT_DIR is created. SF_PROTON names Proton's `proton` script. The plugin's refs/ needs BepInEx.dll and
# the game's UnityEngine.dll.
#
# Each scene gets a fresh game: PhysX solves contacts in the order of its ids and hands freed ids out again, so an
# earlier scene would change the result.
set -euo pipefail
if [ $# -ne 3 ]; then sed -n '2,8s/^# \?//p' "$0"; exit 1; fi
here=$(cd "$(dirname "$0")" && pwd)
game=$(realpath "$1") scenes=$(realpath "$2")
mkdir -p "$3"
out=$(realpath "$3")
(cd "$here" && dotnet build -c Release -v q)
cp "$here/bin/Release/PhysicsRecorder.dll" "$game/BepInEx/plugins/"
windows_path() { echo "Z:${1//\//\\}"; }
export STEAM_COMPAT_CLIENT_INSTALL_PATH=${SF_STEAM_ROOT:-$HOME/.local/share/Steam} STEAM_COMPAT_DATA_PATH=$game-prefix
export WINEDLLOVERRIDES="winhttp=n,b" WINEDEBUG=-all PROTON_USE_XALIA=0
mkdir -p "$STEAM_COMPAT_DATA_PATH"
work=$(mktemp -d)
trap 'rm -rf "$work" "$game/BepInEx/plugins/PhysicsRecorder.dll"' EXIT
cd "$game"
for scene in "$scenes"/*.scene; do
    rm -rf "${work:?}"/*
    mkdir "$work/in" "$work/out"
    cp "$scene" "$work/in/"
    SF_PHYSICS_SCENES=$(windows_path "$work/in") SF_PHYSICS_OUT=$(windows_path "$work/out") \
        timeout -k 5 120 xvfb-run -a "$SF_PROTON" run "$game/StickFight.exe" -batchmode -nographics \
        > "$work/run.log" 2>&1 < /dev/null || true
    [ -e "$work/out/done" ] || { echo "the game stopped early on $scene: see $game/BepInEx/LogOutput.log" >&2; exit 1; }
    mv "$work"/out/*.steps "$out/"
done
