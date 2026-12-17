#!/usr/bin/env bash
# Copyright (c) 2026 The Ycash developers
# Distributed under the MIT software license, see the accompanying
# file LICENSE or https://www.opensource.org/licenses/mit-license.php .
#
# Build the offline page: dist/ycash-pq-paperwallet.html, one self-contained file with the
# generator (WebAssembly, no imports) embedded and a Content-Security-Policy that names the
# page's one script by its hash.
#
# Needs: the toolchain of rust-toolchain.toml with the wasm32-unknown-unknown target, python3,
# and a clang that targets wasm32 for the vendored Falcon C (Linux: the distribution's clang;
# macOS: `brew install llvm`, Apple's clang has no wasm backend). CC_wasm32_unknown_unknown and
# AR_wasm32_unknown_unknown override the search.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$here"

find_tool() { # name...: first that exists
  local t
  for t in "$@"; do
    if command -v "$t" >/dev/null 2>&1; then command -v "$t"; return 0; fi
    if [[ -x "$t" ]]; then echo "$t"; return 0; fi
  done
  return 1
}
if [[ -z "${CC_wasm32_unknown_unknown:-}" ]]; then
  CC_wasm32_unknown_unknown="$(find_tool /opt/homebrew/opt/llvm/bin/clang /usr/local/opt/llvm/bin/clang clang-20 clang-19 clang-18 clang-17 clang-16 clang-15 clang)" \
    || { echo "build-web: no clang found" >&2; exit 1; }
fi
if [[ -z "${AR_wasm32_unknown_unknown:-}" ]]; then
  AR_wasm32_unknown_unknown="$(find_tool "$(dirname "$CC_wasm32_unknown_unknown")/llvm-ar" llvm-ar llvm-ar-20 llvm-ar-19 llvm-ar-18 llvm-ar-17 llvm-ar-16 llvm-ar-15)" \
    || { echo "build-web: no llvm-ar found" >&2; exit 1; }
fi
export CC_wasm32_unknown_unknown AR_wasm32_unknown_unknown
echo 'int main(void){return 0;}' | "$CC_wasm32_unknown_unknown" --target=wasm32-unknown-unknown -c -x c -o /dev/null - 2>/dev/null \
  || { echo "build-web: $CC_wasm32_unknown_unknown cannot target wasm32 (macOS: brew install llvm)" >&2; exit 1; }

target="${CARGO_TARGET_DIR:-$here/target}"
cargo build --locked --release -p ycash-pq-paperwallet-web --target wasm32-unknown-unknown
wasm="$target/wasm32-unknown-unknown/release/ycash_pq_paperwallet_web.wasm"
mkdir -p dist
python3 scripts/assemble-page.py "$wasm" web/page/index.template.html web/page/page.js dist/ycash-pq-paperwallet.html
