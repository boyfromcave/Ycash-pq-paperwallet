#!/usr/bin/env bash
# Copyright (c) 2026 The Ycash developers
# Distributed under the MIT software license, see the accompanying
# file LICENSE or https://www.opensource.org/licenses/mit-license.php .
#
# The generator must hold no network code. Two checks, both blocking in CI:
#
#   1. no crate of a network, TLS, HTTP, async-runtime, database or browser-binding kind is in
#      the dependency graph of the command-line tool or of the web module;
#   2. this repository's own sources never name a socket, a URL fetch or a browser network API
#      (the isolation test, which opens a loopback socket to prove it is refused, is the one
#      exception, and it is not part of any shipped binary).
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$here"
deny='^(tokio|tokio-[a-z-]+|async-std|smol|mio|socket2|hyper|hyper-[a-z-]+|h2|h3|http|http-body|reqwest|ureq|curl|curl-sys|isahc|surf|attohttpc|tonic|tonic-[a-z-]+|prost|rustls|rustls-[a-z-]+|native-tls|openssl|openssl-sys|ring|aws-lc-rs|webpki|webpki-roots|quinn|trust-dns-[a-z-]+|hickory-[a-z-]+|tungstenite|websocket|rusqlite|libsqlite3-sys|sqlx|wasm-bindgen|wasm-bindgen-futures|js-sys|web-sys|gloo|gloo-[a-z-]+)$'
fail=0
check_graph() { # label, cargo tree arguments...
  local label="$1"; shift
  local graph bad
  graph="$(cargo tree --locked -e normal,build --prefix none "$@" | awk '{print $1}' | sort -u)"
  bad="$(printf '%s\n' "$graph" | grep -E "$deny" || true)"
  if [[ -n "$bad" ]]; then
    echo "check-offline: $label links crates it must not:" >&2
    printf '  %s\n' $bad >&2
    fail=1
  else
    echo "check-offline: $label: $(printf '%s\n' "$graph" | wc -l | tr -d ' ') crates, none on the deny list"
  fi
}
check_graph "the command-line tool" -p ycash-pq-paperwallet
check_graph "the web module (wasm32)" -p ycash-pq-paperwallet-web --target wasm32-unknown-unknown

words='std::net|TcpStream|TcpListener|UdpSocket|ToSocketAddrs|fetch\(|XMLHttpRequest|WebSocket|sendBeacon|EventSource|navigator\.serviceWorker|importScripts'
hits="$(grep -rnE "$words" lib/src cli/src web/src web/page || true)"
if [[ -n "$hits" ]]; then
  echo "check-offline: network code in the sources:" >&2
  printf '%s\n' "$hits" >&2
  fail=1
else
  echo "check-offline: no network API named in lib/src, cli/src, web/src or web/page"
fi
exit $fail
