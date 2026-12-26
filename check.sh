#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked --quiet -- -D warnings
cargo test --workspace --locked --quiet
if git ls-files | grep -iE '(^|/)Assembly-CSharp[^/]*\.dll$'; then
  echo "check: a game file is committed" >&2
  exit 1
fi
if unzip -l sf-multiplayer-StickFight-Installer.zip | grep -i 'Assembly-CSharp'; then
  echo "check: the installer zip contains a game file" >&2
  exit 1
fi
echo "check: ok"
