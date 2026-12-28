#!/bin/bash
set -euo pipefail
if [ $# -ne 2 ]; then
    echo "usage: record.sh GAME_DIR OUT_FILE
Calls the engine's maths functions in the game, hidden, and writes what went in and what came out, bit for bit.
GAME_DIR is a copy of the game with BepInEx. SF_PROTON names Proton's proton script. The plugin's refs/ needs
BepInEx.dll and the game's UnityEngine.dll."
    exit 1
fi
here=$(cd "$(dirname "$0")" && pwd)
game=$(realpath "$1")
mkdir -p "$(dirname "$2")" "$game-prefix"
out=$(realpath "$2")
(cd "$here" && dotnet build -c Release -v q)
trap 'rm -f "$game/BepInEx/plugins/ValueRecorder.dll" "$out.done"' EXIT
cp "$here/bin/Release/ValueRecorder.dll" "$game/BepInEx/plugins/"
export STEAM_COMPAT_CLIENT_INSTALL_PATH=${SF_STEAM_ROOT:-$HOME/.local/share/Steam} STEAM_COMPAT_DATA_PATH=$game-prefix
export WINEDLLOVERRIDES="winhttp=n,b" WINEDEBUG=-all PROTON_USE_XALIA=0
cd "$game"
SF_VALUES_OUT="Z:${out//\//\\}" timeout -k 5 120 xvfb-run -a "$SF_PROTON" run "$game/StickFight.exe" -batchmode -nographics \
    > /dev/null 2>&1 < /dev/null || true
[ -e "$out.done" ] || { echo "the game stopped early: see $game/BepInEx/LogOutput.log" >&2; exit 1; }
