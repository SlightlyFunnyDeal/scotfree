#!/bin/sh
# Builds the engine and client for a browser into pkg/, typed by bindings/.
set -eu
cd "$(dirname "$0")"
command -v wasm-opt >/dev/null || {
    echo "build.sh: wasm-opt not found; install binaryen" >&2
    exit 1
}
# Small over fast, for this build alone: the native release keeps its own.
export CARGO_PROFILE_RELEASE_OPT_LEVEL=z
export CARGO_PROFILE_RELEASE_LTO=true
export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1
export CARGO_PROFILE_RELEASE_STRIP=true
cargo rustc --lib --crate-type cdylib --release --target wasm32-unknown-unknown
# Weak references free what the page drops, as a garbage-collected value is.
wasm-bindgen --target web --weak-refs --out-dir pkg \
    "${CARGO_TARGET_DIR:-../../target}/wasm32-unknown-unknown/release/scotfree.wasm"
# rustc's default wasm32 features, which wasm-opt must be told it may keep.
wasm-opt -Oz --enable-bulk-memory --enable-multivalue --enable-mutable-globals \
    --enable-nontrapping-float-to-int --enable-reference-types --enable-sign-ext \
    pkg/scotfree_bg.wasm -o pkg/scotfree_bg.wasm
