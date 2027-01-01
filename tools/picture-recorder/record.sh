#!/bin/bash
set -euo pipefail
if [ $# -lt 3 ]; then
    cat >&2 <<'USAGE'
usage: record.sh GAME_DIR OUT_DIR LEVEL...
Loads each level in the real game and saves two pictures of its first moment: N-plain.png without the post effects and
N-screen.png as on the screen. A level is a number, or the folder of a map from the level editor. GAME_DIR is a copy of the game with BepInEx, its prefix is GAME_DIR-prefix. The game opens on the screen of
DISPLAY and draws with its graphics card.
SF_PROTON names Proton's `proton` script. The plugin's refs/ needs BepInEx.dll, 0Harmony.dll and the game's
Assembly-CSharp.dll and UnityEngine.dll. The pictures hold game art and stay local.
USAGE
    exit 1
fi
here=$(cd "$(dirname "$0")" && pwd)
game=$(realpath "$1")
mkdir -p "$2" "$game-prefix"
out=$(realpath "$2")
shift 2
rm -f "$out/done"
(cd "$here" && dotnet build -c Release -v q)
cp "$here/bin/Release/PictureRecorder.dll" "$game/BepInEx/plugins/"
trap 'rm -f "$game/BepInEx/plugins/PictureRecorder.dll"' EXIT
windows_path() { echo "Z:${1//\//\\}"; }
export STEAM_COMPAT_CLIENT_INSTALL_PATH=${SF_STEAM_ROOT:-$HOME/.local/share/Steam} STEAM_COMPAT_DATA_PATH=$game-prefix
export WINEDLLOVERRIDES="winhttp=n,b" WINEDEBUG=-all PROTON_USE_XALIA=0
maps=()
for map in "$@"; do
    if [ -d "$map" ]; then maps+=("$(windows_path "$(realpath "$map")")"); else maps+=("$map"); fi
done
SF_PICTURE_MAPS=$(IFS=,; echo "${maps[*]}") SF_PICTURE_OUT=$(windows_path "$out")
export SF_PICTURE_MAPS SF_PICTURE_OUT
cd "$game"
timeout -k 5 "${SF_PICTURE_SECONDS:-300}" "$SF_PROTON" run "$game/StickFight.exe" \
    -screen-fullscreen 0 -logFile "$out/unity.log" > "$out/run.log" 2>&1 < /dev/null &
runner=$!
while [ ! -e "$out/done" ] && kill -0 "$runner" 2>/dev/null; do sleep 1; done
# The game often hangs while it quits, and its processes outlive the runner. When its main thread is gone, only the
# other threads still tell the environment.
for process in /proc/[0-9]*; do
    if grep -qzxF "SF_PICTURE_OUT=$SF_PICTURE_OUT" "$process"/task/*/environ 2>/dev/null \
        && [ "$(readlink "$process/exe")" != "$(readlink "/proc/$$/exe")" ]; then
        kill -9 "${process#/proc/}" 2>/dev/null || true
    fi
done
[ -e "$out/done" ] || { echo "the game stopped early: see $out/unity.log and $game/BepInEx/LogOutput.log" >&2; exit 1; }
