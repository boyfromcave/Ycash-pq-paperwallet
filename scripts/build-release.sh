#!/usr/bin/env bash
# Copyright (c) 2026 The Ycash developers
# Distributed under the MIT software license, see the accompanying
# file LICENSE or https://www.opensource.org/licenses/mit-license.php .
#
# Reproducible release build (docs/reproducible-builds.md): the command-line tool for this
# machine and the offline page, into dist/, with dist/SHA256SUMS.
#
# The same commit, the same toolchain (rust-toolchain.toml), the same C compiler and the same
# operating system image give the same bytes, wherever the checkout lives: absolute paths are
# mapped away, the target directory is the repository's own, and nothing reads the clock.
# The offline page is the same bytes on every operating system: its C is compiled by one pinned
# clang (scripts/fetch-wasm-clang.sh), never by the machine's own, and cargo is told one host
# name for it everywhere (scripts/rustc-one-host.sh).
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$here"
export CARGO_TARGET_DIR="$here/target"
export CARGO_INCREMENTAL=0
export SOURCE_DATE_EPOCH="$(git log -1 --format=%ct 2>/dev/null || echo 0)"
cargo_home="${CARGO_HOME:-$HOME/.cargo}"
remap="--remap-path-prefix=$here=/build --remap-path-prefix=$cargo_home=/cargo --remap-path-prefix=$HOME=/home"
# The C in the graph (the vendored Falcon, secp256k1): no absolute path in its objects either.
export CFLAGS="${CFLAGS:-} -ffile-prefix-map=$here=/build -ffile-prefix-map=$cargo_home=/cargo"
# RUSTFLAGS would replace the wasm32 flags of .cargo/config.toml, so each target gets its own.
host="$(rustc -vV | sed -n 's/^host: //p')"
host_var="CARGO_TARGET_$(printf '%s' "$host" | tr 'a-z-' 'A-Z_')_RUSTFLAGS"
host_flags="$remap"
# macOS: the linker hashes the debug map (object file paths) into the binary's LC_UUID even
# though the map is stripped afterwards; -S keeps it out of the link.
case "$host" in *apple-darwin) host_flags="$host_flags -C link-arg=-Wl,-S" ;; esac
export "$host_var=$host_flags"
export CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS="--cfg getrandom_backend=\"custom\" $remap"

rm -rf dist && mkdir -p dist
cargo build --locked --release -p ycash-pq-paperwallet --target "$host"
cp "target/$host/release/ycash-pq-paperwallet" "dist/ycash-pq-paperwallet-$host"
wasm_clang="$(scripts/fetch-wasm-clang.sh)"
# The pinned clang ships a WASI C library; the page's target has none and the crates bring the
# few headers they need, so the compiler is pointed away from its own.
YPW_RUSTC="$(rustup which rustc)" RUSTC="$here/scripts/rustc-one-host.sh" \
  CFLAGS_wasm32_unknown_unknown="$CFLAGS --sysroot=/nonexistent" \
  CC_wasm32_unknown_unknown="$wasm_clang/bin/clang" AR_wasm32_unknown_unknown="$wasm_clang/bin/llvm-ar" scripts/build-web.sh
node scripts/test-web.mjs dist/ycash-pq-paperwallet.html
(cd dist && { shasum -a 256 ycash-pq-paperwallet-* ycash-pq-paperwallet.html 2>/dev/null || sha256sum ycash-pq-paperwallet-* ycash-pq-paperwallet.html; } | tee SHA256SUMS)
