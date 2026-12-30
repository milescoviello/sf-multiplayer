#!/usr/bin/env bash
# The game's own Mono gives the game's bits: it calculates floats in 64 bits, a newer one in 32.
set -euo pipefail
if [[ $# -lt 2 ]]; then
    echo "usage: run.sh GAME_DATA PROJECT_FOLDER [ARGUMENT...]" >&2
    exit 2
fi
here=$(cd "$(dirname "$0")" && pwd)
data=$(cd "$1" && pwd)
project=$(cd "$2" && pwd)
shift 2
build=$(mktemp -d)
trap 'rm -rf "$build"' EXIT
x86_64-w64-mingw32-gcc -O2 -Wall -Werror -Wno-unused-parameter -o "$build/runner.exe" "$here/runner.c"
for library in XInputInterface64:xinput CSteamworks:steam; do
    x86_64-w64-mingw32-gcc -shared -nostdlib -Wl,--entry=0 -o "$build/${library%:*}.dll" "$here/${library#*:}.def"
done
dotnet build -c Release -v quiet --nologo -p:GameData="$data" -o "$build/program" "$project"
program=("$build"/program/*.exe)
export WINEPREFIX=${WINEPREFIX:-$build/prefix} WINEDEBUG=${WINEDEBUG:--all} WINEDLLOVERRIDES="mscoree,mshtml="
wine "$build/runner.exe" "$data" "${program[0]}" "$@"
