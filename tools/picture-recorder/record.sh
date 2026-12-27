#!/bin/bash
set -euo pipefail
if [ $# -lt 3 ]; then
    cat >&2 <<'USAGE'
usage: record.sh GAME_DIR OUT_DIR LEVEL...
Loads each level number in the real game, hidden, and saves two pictures of its first moment: N-plain.png without the
post effects and N-final.png with them. GAME_DIR is a copy of the game with BepInEx, its prefix is GAME_DIR-prefix.
SF_PROTON names Proton's `proton` script. The plugin's refs/ needs BepInEx.dll and the game's Assembly-CSharp.dll and
UnityEngine.dll. The pictures hold game art and stay local.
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
# DXVK crashes on Xvfb, whose screen reports 0 Hz.
export PROTON_USE_WINED3D=1
SF_PICTURE_MAPS=$(IFS=,; echo "$*") SF_PICTURE_OUT=$(windows_path "$out")
export SF_PICTURE_MAPS SF_PICTURE_OUT
cd "$game"
timeout -k 5 "${SF_PICTURE_SECONDS:-300}" xvfb-run -a -s "-screen 0 1920x1080x24" "$SF_PROTON" run "$game/StickFight.exe" \
    -screen-fullscreen 0 -logFile "$out/unity.log" > "$out/run.log" 2>&1 < /dev/null &
runner=$!
while [ ! -e "$out/done" ] && kill -0 "$runner" 2>/dev/null; do sleep 1; done
# The game often hangs while it quits, and its processes outlive the runner.
for process in /proc/[0-9]*; do
    if { tr '\0' '\n' < "$process/environ"; } 2>/dev/null | grep -qxF "SF_PICTURE_OUT=$SF_PICTURE_OUT" \
        && [ "$(readlink "$process/exe")" != "$(readlink "/proc/$$/exe")" ]; then
        kill -9 "${process#/proc/}" 2>/dev/null || true
    fi
done
[ -e "$out/done" ] || { echo "the game stopped early: see $out/unity.log and $game/BepInEx/LogOutput.log" >&2; exit 1; }
