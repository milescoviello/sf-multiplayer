#!/bin/bash
set -euo pipefail
if [ $# -ne 3 ]; then
    echo "usage: record.sh GAME_DIR PLAYS_DIR OUT_DIR
Runs every *.play file with a real character in the game, hidden, and writes one *.steps file each to OUT_DIR.
GAME_DIR is a copy of the game with BepInEx. SF_PROTON names Proton's proton script. The plugin's refs/ needs
BepInEx.dll, 0Harmony.dll and the game's UnityEngine.dll and Assembly-CSharp.dll."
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
export work out game
export -f windows_path
cd "$game"
# A fresh game per play: PhysX hands freed ids out again and solves in their order, so an earlier play would show.
record() {
    local own="$work/$(basename "$1" .play)"
    mkdir -p "$own/in" "$own/out"
    cp "$1" "$own/in/"
    # Wine sometimes hangs when several programs start it at once: they start apart, and one that hangs starts again.
    for _ in 1 2 3; do
        flock "$work/start" sleep 3
        SF_CHARACTER_PLAYS=$(windows_path "$own/in") SF_CHARACTER_OUT=$(windows_path "$own/out") \
            timeout -k 5 150 xvfb-run -a "$SF_PROTON" run "$game/StickFight.exe" -batchmode -nographics \
            > "$own/run.log" 2>&1 < /dev/null || true
        [ -e "$own/out/done" ] && mv "$own"/out/*.steps "$out/" && return
    done
    echo "the game stopped early on $1: see $game/BepInEx/LogOutput.log" >&2
    return 1
}
export -f record
at_once=$(($(nproc) / 3 + 1))
printf '%s\0' "$plays"/*.play | xargs -0 -P "$at_once" -I{} bash -c 'record "$1"' _ {}
