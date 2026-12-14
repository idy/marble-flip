#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
: "${EMSDK:?Source emsdk_env.sh before building the web game}"
toolchain="$EMSDK/upstream/emscripten"
export CMAKE_TOOLCHAIN_FILE_wasm32_unknown_emscripten="$toolchain/cmake/Modules/Platform/Emscripten.cmake"
export BINDGEN_EXTRA_CLANG_ARGS_wasm32_unknown_emscripten="--sysroot=\"$toolchain/cache/sysroot\""
export EMCC_CFLAGS="-sUSE_GLFW=3"
exec "${PYTHON:-python3}" scripts/pack.py web "$@"
