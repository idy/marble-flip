# Marble Flip

Develop the one-device survival game in [README.md](README.md). Keep gameplay, control labels and the English and Simplified Chinese Store listing in sync.

- Use `./scripts/dev.sh build` and `./scripts/dev.sh run` for desktop. Test before each commit with `./scripts/dev.sh test`. Before release, run `./scripts/dev.sh package aarch64-unknown-linux-gnu wasm32-unknown-emscripten`, `./scripts/dev.sh test-web` and the gizlet-dev project checker.
- Keep the simulation deterministic at 120 Hz. Require one live team to settle a match. Coins belong only to the current table.
- Support 640×480, 1024×768 and wide layouts. Use gizlet/device-input, including launcher mapping and A/B swap. Respect GIZLET_LANG and GIZLET_SAVE_DIR. The web player uses the Gizlet guest bridge.
- Preserve the GitHub Store identity, package targets and plain base version. Main publishes dev, matching tags on main publish stable. Keep version stamping in the shared action.
- Code is MIT. Respect [ASSETS.md](ASSETS.md) for the separate original art and audio rights and keep third-party notices with redistributions.

Started with [gizlet/skill](https://github.com/gizlet/skill) at `80a952f653df8349f39c9d5e82708fe6daf32ca2`.
