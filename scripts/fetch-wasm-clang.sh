#!/usr/bin/env bash
# Copyright (c) 2026 The Ycash developers
# Distributed under the MIT software license, see the accompanying
# file LICENSE or https://www.opensource.org/licenses/mit-license.php .
#
# The C compiler of the release build of the offline page: one pinned clang (the WebAssembly
# project's wasi-sdk, the same LLVM sources for every host), fetched once into .toolchain/ and
# checked against the SHA-256 written here. Prints the directory that holds bin/clang and
# bin/llvm-ar.
#
# The page holds C (the vendored Falcon, secp256k1). Compiled by whatever clang a machine has,
# it differs from machine to machine; compiled by this one, it is the same bytes on Linux and
# on macOS (docs/reproducible-builds.md).
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
version=35
release="wasi-sdk-$version.0"
case "$(uname -s)-$(uname -m)" in
  Linux-x86_64)  plat=x86_64-linux; sum=92848e3c1e3ba924d88489232ab916af7e7ff143ae9dd5f0e437ee0ba4e88d72 ;;
  Linux-aarch64) plat=arm64-linux;  sum=9f80f1cf1a9fcbcd205a9ac1f0a73b3e979b1f21a91838969429a4fd6401c76d ;;
  Darwin-arm64)  plat=arm64-macos;  sum=257b6c4cf1fa06006418c59e7c53a5ccf7d7020a8f18698ddef5550c17db3109 ;;
  Darwin-x86_64) plat=x86_64-macos; sum=6499bc021cfe4d9130505ea54e3fa2334c994db8839051fb400eefbbe55f3b52 ;;
  *) echo "fetch-wasm-clang: no pinned compiler for $(uname -s) $(uname -m)" >&2; exit 1 ;;
esac
dir="$here/.toolchain/$release-$plat"
if [[ ! -x "$dir/bin/clang" ]]; then
  mkdir -p "$here/.toolchain"
  tarball="$here/.toolchain/$release-$plat.tar.gz"
  curl -fsSL --retry 3 -o "$tarball" \
    "https://github.com/WebAssembly/wasi-sdk/releases/download/wasi-sdk-$version/$release-$plat.tar.gz" >&2
  got="$({ shasum -a 256 "$tarball" 2>/dev/null || sha256sum "$tarball"; } | cut -d' ' -f1)"
  [[ "$got" == "$sum" ]] || { echo "fetch-wasm-clang: $tarball has SHA-256 $got, expected $sum" >&2; rm -f "$tarball"; exit 1; }
  tar -xzf "$tarball" -C "$here/.toolchain"
  rm -f "$tarball"
  [[ -x "$dir/bin/clang" ]] || { echo "fetch-wasm-clang: no bin/clang in $dir" >&2; exit 1; }
fi
echo "$dir"
