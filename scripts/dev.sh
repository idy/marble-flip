#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
mode=${1:-}
if [[ $# -gt 0 ]]; then
    shift
fi
case "$mode" in
    run) exec cargo run --locked "$@" ;;
    build) exec cargo build --locked "$@" ;;
    test) exec cargo test --locked "$@" ;;
    package) exec bash scripts/package.sh "$@" ;;
    web) exec bash scripts/web.sh "$@" ;;
    test-web) exec bash scripts/test-web.sh "$@" ;;
    *) echo 'Usage: scripts/dev.sh {run|build|test|package|web|test-web} [arguments]' >&2; exit 2 ;;
esac
