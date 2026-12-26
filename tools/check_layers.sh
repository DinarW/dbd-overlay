#!/usr/bin/env bash
# Checks which part of the overlay uses what: the core works without Windows
# and Tauri, and only src-tauri/src/platform calls Windows.
set -euo pipefail
cd "$(dirname "$0")/.."

tree=$(cargo tree --locked -p overlay-core -e normal --target all --prefix none)
if grep -E '^(tauri|windows)' <<<"$tree"; then
  echo "crates/core must not depend on these." >&2
  exit 1
fi
if grep -rnE '\bwindows(_sys)?::' src-tauri/src --include='*.rs' --exclude-dir=platform; then
  echo "Calls to Windows belong in src-tauri/src/platform." >&2
  exit 1
fi
