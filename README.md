# Marble Flip · 弹珠翻盘

[Play online](https://gizlet.io/play/github.com/idy/marble-flip) · [Gizlet Store](https://gizlet.io/github.com/idy/marble-flip)

A quick survival game for one to five people sharing one screen. Capture tiles on each rebound. At 100 charge your marble hunts the nearest rival. A giant can eat a normal marble, and taking a rival's last tile also knocks them out. The last team alive wins. A round typically takes half a minute.

## Scope

- Party table for two to five players. Add seats before launch and agree on free play, one or two coins per seat. Watch the marbles play automatically. The survivor takes the pot. Cancel for a full refund. Coins stay at the table, with no purchases or cash value.
- Solo against the CPU. Each side can trigger Bolt, Giant and Split once each in addition to automatic pickups.
- Duel Lab with a portrait board, two teams, manual item combos, slow motion, rewind and replay.
- Gizlet OS handhelds and the Gizlet web player, with English and Simplified Chinese. One Rust game runs on both.

## Controls

Use the D-pad to choose and adjust, A to confirm, B to back out. Start launches or pauses a round. Select changes language. L/R adjust the player count or simulation speed. In Solo and Lab, A, X and Y activate Bolt, Giant and Split. In Lab, up/down select a team and left/right seek. The pause menu includes sound and exit options.

The SDK defaults are arrows or WASD, Enter/Space/K for A, J/Backspace for B, I and U for X and Y, Q/E for L/R, P for Start and O for Select. Launcher preferences take precedence.

## Development

Use Rust 1.88+ with Cargo, CMake, Clang, pkg-config, Node.js 22+, Python 3.11+ and raylib 6.0 build prerequisites. On macOS use Xcode Command Line Tools and Homebrew packages cmake, pkg-config, python, zig and squashfs. On Ubuntu install build-essential, cmake, libclang-dev, libgl1-mesa-dev, libx11-dev, libxcursor-dev, libxi-dev, libxinerama-dev, libxrandr-dev and squashfs-tools. Set PYTHON to your Python 3.11+ interpreter if necessary.

- `./scripts/dev.sh build` builds the desktop executable.
- `./scripts/dev.sh run --release` opens the desktop game.
- `./scripts/dev.sh test` runs deterministic tests without a window.
- `./scripts/dev.sh package aarch64-unknown-linux-gnu wasm32-unknown-emscripten` builds both packages in dist. Install both targets with rustup, source emsdk_env.sh for Emscripten 7.0.1, use Zig 0.17.1 and set GIZLET_RAYLIB_LIB to the Gizlet OS Runtime 1 raylib 6.0 library directory.
- `npm ci --prefix web`, `web/node_modules/.bin/playwright install chromium` and `./scripts/dev.sh test-web` exercise the standalone game and sandboxed player.

The executable starts in src/main.rs. Store metadata lives in gizlet.toml. Pushing main publishes a development build via GitHub Actions. Pushing a matching version tag on main publishes a stable release. Keep the version in gizlet.toml free of prerelease suffixes.

## Rights

Copyright © 2026 idy. [MIT](LICENSE) for source code. Original game art and sound effects are separately copyrighted. See [asset notices](ASSETS.md).

## Implementation and captures

- `src/game.rs` owns controller flow, the replay event log and table accounting. `src/sim.rs` owns collisions, drops, charging, eliminations and the deterministic 120 Hz clock. The Duel Lab comeback uses seed 994279.
- `src/ui.rs` renders the same field and controls for every target. `src/audio.rs` synthesizes the sounds. The browser reads input and stores language and sound preferences via the Gizlet guest SDK. The native game uses GIZLET_LANG and GIZLET_SAVE_DIR.
- `GIZLET_LANG=zh-CN MARBLE_CAPTURE=target/captures ./scripts/dev.sh run --release` captures the game in a hidden desktop window at 640×480, 1024×768 and 1280×720. See store/key-art.md for the exact scenes. Captures use real seeded rounds without modifying user saves.
- `scripts/font.py /path/to/full/GizletSans-Bold.ttf` (Python with fonttools 4.69.1) regenerates the fallback font after UI changes. The Runtime 1 font takes precedence when available. The source font and notices are in ASSETS.md.
- The release workflow runs Rust tests, compiles and packages ARM64 and WebAssembly and runs browser tests in both page modes before handing both packages to the Store publisher.
