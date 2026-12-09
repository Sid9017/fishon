#!/usr/bin/env bash
# The project's commands; README.md describes each. Adapted from gizlet/lights-on and gizlet/overeaten (MIT).
set -euo pipefail
cd "$(dirname "$0")/.."
command=${1:-run}
if (($#)); then shift; fi
case "$command" in
  run) exec cargo run --locked --release -- "$@" ;;
  test) exec cargo test --locked "$@" ;;
  build) exec cargo build --locked --release "$@" ;;
  package)
    if (($# == 0)); then set -- aarch64-unknown-linux-gnu; fi
    for target in "$@"; do
      ./scripts/package.sh "$PWD/dist/$target" "$target"
    done ;;
  web) exec bash scripts/web.sh ;;
  shots) exec bash scripts/shots.sh "$@" ;;
  *) echo "Unknown command: $command (run, test, build, package [TARGET...], web, shots)" >&2; exit 2 ;;
esac
