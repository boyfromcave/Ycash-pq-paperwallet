#!/bin/sh
# Copyright (c) 2026 The Ycash developers
# Distributed under the MIT software license, see the accompanying
# file LICENSE or https://www.opensource.org/licenses/mit-license.php .
#
# rustc for the release build of the offline page (scripts/build-release.sh sets RUSTC to this
# file and YPW_RUSTC to the real compiler). It is the real rustc in every respect but one: asked
# for its version (`-vV`), it names the same host on every machine.
#
# Cargo hashes that version text, host line included, into the metadata of every crate it
# compiles, and the metadata goes into every symbol name. The WebAssembly module has no host
# code in it, yet built on macOS it had other symbol hashes than built on Linux, so the linker
# ordered and merged its functions differently and the page was not the same bytes. With one
# host line the module is the same wherever it is built (docs/reproducible-builds.md).
: "${YPW_RUSTC:?set YPW_RUSTC to the real rustc}"
if [ "$*" = "-vV" ]; then
  "$YPW_RUSTC" -vV | sed 's/^host: .*/host: x86_64-unknown-linux-gnu/'
else
  exec "$YPW_RUSTC" "$@"
fi
