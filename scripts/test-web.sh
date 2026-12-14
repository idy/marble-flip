#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ ! -f dist/web/index.html ]]; then
    echo 'Build the game first with ./scripts/dev.sh web' >&2
    exit 1
fi
if [[ ! -d web/node_modules/playwright ]]; then
    echo 'Run npm ci --prefix web && web/node_modules/.bin/playwright install chromium' >&2
    exit 1
fi
sdk=$("${PYTHON:-python3}" scripts/pack.py sdk)
exec node web/playtest.mjs "$sdk" "$@"
