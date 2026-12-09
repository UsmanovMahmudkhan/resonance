#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
unset NO_COLOR
bash scripts/bootstrap.sh
trunk build --release --locked
test -s dist/index.html
find dist -maxdepth 1 -name '*.wasm' -size +0c | grep -q .
find dist -maxdepth 1 -name '*.js' -size +0c | grep -q .
node scripts/build-headers.mjs
