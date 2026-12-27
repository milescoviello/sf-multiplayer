#!/bin/bash
set -euo pipefail
if [ $# -ne 3 ]; then
    echo "usage: record.sh GAME_DIR PLAYS_DIR OUT_DIR
Runs every *.play file with a real character in the game, hidden, and writes one *.steps file each to OUT_DIR.
GAME_DIR is a copy of the game with BepInEx. SF_PROTON names Proton's proton script. The plugin's refs/ needs
BepInEx.dll and the game's UnityEngine.dll and Assembly-CSharp.dll."
    exit 1
fi
here=$(cd "$(dirname "$0")" && pwd)
game=$(realpath "$1") plays=$(realpath "$2")
mkdir -p "$3" "$game-prefix"
out=$(realpath "$3")
(cd "$here" && dotnet build -c Release -v q)
cp "$here/bin/Release/CharacterRecorder.dll" "$game/BepInEx/plugins/"
windows_path() { echo "Z:${1//\//\\}"; }
export STEAM_COMPAT_CLIENT_INSTALL_PATH=${SF_STEAM_ROOT:-$HOME/.local/share/Steam} STEAM_COMPAT_DATA_PATH=$game-prefix
export WINEDLLOVERRIDES="winhttp=n,b" WINEDEBUG=-all PROTON_USE_XALIA=0
work=$(mktemp -d)
trap 'rm -rf "$work" "$game/BepInEx/plugins/CharacterRecorder.dll"' EXIT
cd "$game"
# A fresh game per play: PhysX hands freed ids out again and solves in their order, so an earlier play would show.
for play in "$plays"/*.play; do
    rm -rf "${work:?}"/*
    mkdir "$work/in" "$work/out"
    cp "$play" "$work/in/"
    SF_CHARACTER_PLAYS=$(windows_path "$work/in") SF_CHARACTER_OUT=$(windows_path "$work/out") \
        timeout -k 5 120 xvfb-run -a "$SF_PROTON" run "$game/StickFight.exe" -batchmode -nographics \
        > "$work/run.log" 2>&1 < /dev/null || true
    [ -e "$work/out/done" ] || { echo "the game stopped early on $play: see $game/BepInEx/LogOutput.log" >&2; exit 1; }
    mv "$work"/out/*.steps "$out/"
done
