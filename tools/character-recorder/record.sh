#!/bin/bash
set -euo pipefail
if [ $# -ne 3 ]; then
    echo "usage: record.sh GAME_DIR PLAYS_DIR OUT_DIR
Runs every *.play file with real characters in the game and writes one *.steps file each to OUT_DIR. The games open on
the screen of DISPLAY and draw with its graphics card.
GAME_DIR is a copy of the game with BepInEx. SF_PROTON names Proton's proton script. The plugin's refs/ needs
BepInEx.dll, 0Harmony.dll and the game's UnityEngine.dll, UnityEngine.UI.dll, Assembly-CSharp.dll and
TextMeshPro-1.0.55.56.0b9.dll."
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
# The game often hangs while it quits, and its process outlives the runner. When its main thread is gone, only the
# other threads still tell the environment. Wine's own programs have it from the first game and serve them all.
close() {
    for process in /proc/[0-9]*; do
        if [ "$(cat "$process/comm" 2>/dev/null)" = StickFight.exe ] \
            && grep -qzxF "SF_CHARACTER_OUT=$1" "$process"/task/*/environ 2>/dev/null; then
            kill -9 "${process#/proc/}" 2>/dev/null || true
        fi
    done
}
# A fresh game per play: PhysX hands freed ids out again and solves in their order, so an earlier play would show.
record() {
    local own="$work/$(basename "$1" .play)" runner
    mkdir -p "$own/in" "$own/out"
    cp "$1" "$own/in/"
    [ ! -d "${1%.play}.levels" ] || cp -r "${1%.play}.levels" "$own/in/levels"
    # Wine sometimes hangs when several programs start it at once: they start apart, and one that hangs starts again.
    for _ in 1 2 3; do
        flock "$work/start" sleep 3
        SF_CHARACTER_PLAYS=$(windows_path "$own/in") SF_CHARACTER_OUT=$(windows_path "$own/out") \
            timeout -k 5 150 "$SF_PROTON" run "$game/StickFight.exe" -screen-fullscreen 0 \
            > "$own/run.log" 2>&1 < /dev/null &
        runner=$!
        while [ ! -e "$own/out/done" ] && kill -0 "$runner" 2>/dev/null; do sleep 1; done
        close "$(windows_path "$own/out")"
        [ -e "$own/out/done" ] && rm "$own/out/done" && mv "$own"/out/* "$out/" && return
    done
    echo "the game stopped early on $1: see $game/BepInEx/LogOutput.log" >&2
    return 1
}
export -f close record
at_once=$(($(nproc) / 3 + 1))
printf '%s\0' "$plays"/*.play | xargs -0 -P "$at_once" -I{} bash -c 'record "$1"' _ {}
