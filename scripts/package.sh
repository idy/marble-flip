#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

build_arm() (
    : "${GIZLET_RAYLIB_LIB:?Set GIZLET_RAYLIB_LIB to the Runtime 1 raylib 6.0 directory}"
    export GIZLET_RAYLIB_LIB
    GIZLET_RAYLIB_LIB=$(cd "$GIZLET_RAYLIB_LIB" && pwd)
    local zig_lib headers
    zig_lib=$(zig env | sed -nE 's/.*(\.lib_dir = |"lib_dir": *)"([^"]+)".*/\2/p')
    headers="$zig_lib/libc/include"
    if [[ ! -d "$headers/generic-glibc" ]]; then
        echo "Missing Zig glibc headers under $headers" >&2
        exit 1
    fi
    export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER="$PWD/scripts/zig-cc"
    export CC_aarch64_unknown_linux_gnu="$PWD/scripts/zig-cc"
    export BINDGEN_EXTRA_CLANG_ARGS_aarch64_unknown_linux_gnu="-isystem \"$headers/aarch64-linux-gnu\" -isystem \"$headers/generic-glibc\" -isystem \"$headers/any-linux-any\""
    "${PYTHON:-python3}" scripts/pack.py arm
)

if [[ $# -eq 0 ]]; then
    set -- aarch64-unknown-linux-gnu
fi
for target in "$@"; do
    case "$target" in
        aarch64-unknown-linux-gnu|wasm32-unknown-emscripten) ;;
        *) echo "Unsupported Marble Flip package target '$target'" >&2; exit 2 ;;
    esac
done
for target in "$@"; do
    case "$target" in
        aarch64-unknown-linux-gnu) build_arm ;;
        wasm32-unknown-emscripten) bash scripts/web.sh --package ;;
    esac
done
