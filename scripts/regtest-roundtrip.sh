#!/usr/bin/env bash
# Copyright (c) 2026 The Ycash developers
# Distributed under the MIT software license, see the accompanying
# file LICENSE or https://www.opensource.org/licenses/mit-license.php .
#
# The round trip a paper wallet exists for, on a private regtest chain:
#
#   1. make a sheet (one FN-DSA-512, one SLH-DSA, one Sapling, one transparent address);
#   2. pay each address from a ycashd wallet that does not hold its key;
#   3. import each printed secret with the RPC the sheet names, and check that the node reports
#      the printed address;
#   4. spend from each address, mine, and check the payment arrived.
#
# With YEW_CLI set to a `yew-cli` binary it also checks that YEW derives the sheet's addresses
# from the sheet's recovery phrase alone (offline; no server is contacted).
#
#   YCASHD=/path/ycashd YCASH_CLI=/path/ycash-cli [YEW_CLI=/path/yew-cli] scripts/regtest-roundtrip.sh
#
# Needs ycashd 6.25 or later (the vault upgrade with post-quantum addresses), python3, and the
# Zcash parameters ycashd loads at start. Everything runs in a temporary directory, on
# 127.0.0.1, with no peer; nothing here touches a real network or a real wallet.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
: "${YCASHD:?set YCASHD to a ycashd 6.25 (or later) binary}"
: "${YCASH_CLI:?set YCASH_CLI to its ycash-cli}"
paper="${PAPERWALLET:-}"
if [[ -z "$paper" ]]; then
  (cd "$here" && cargo build --locked --release -p ycash-pq-paperwallet)
  paper="${CARGO_TARGET_DIR:-$here/target}/release/ycash-pq-paperwallet"
fi
port="${RPCPORT:-28765}"
dir="$(mktemp -d "${TMPDIR:-/tmp}/ypw-roundtrip.XXXXXX")"
cli() { "$YCASH_CLI" -regtest -datadir="$dir/node" -rpcport="$port" -rpcuser=ypw -rpcpassword=ypw "$@"; }
stop() {
  cli stop >/dev/null 2>&1 || true
  wait 2>/dev/null || true
  [[ "${KEEP:-}" == 1 ]] && echo "kept $dir" || rm -r "$dir"
}
trap stop EXIT
field() { python3 -c 'import json,sys; d=json.load(open(sys.argv[1])); a=[e for e in d["addresses"] if e["type"]==sys.argv[2]][0]; print(a[sys.argv[3]])' "$dir/sheet.json" "$1" "$2"; }
say() { printf '\n== %s\n' "$*"; }

say "1. a sheet for regtest"
"$paper" --regtest --entropy "regtest round trip" -q 1 -s 1 -z 1 -t 1 "$dir/sheet.json"
python3 -c 'import json,sys; d=json.load(open(sys.argv[1])); open(sys.argv[2],"w").write(d["recovery_phrase"]+"\n"); [print("  ", a["type"], a["address"]) for a in d["addresses"]]' "$dir/sheet.json" "$dir/phrase.txt"

if [[ -n "${YEW_CLI:-}" ]]; then
  say "YEW derives the same addresses from the phrase"
  yew() { "$YEW_CLI" --network regtest --wallet "$dir/yew.sqlite" --seed-file "$dir/phrase.txt" "$@"; }
  [[ "$(yew pq-address)" == "$(field falcon address)" ]] || { echo "FN-DSA-512 address differs in YEW" >&2; exit 1; }
  [[ "$(yew pq-address --slh)" == "$(field slh-dsa address)" ]] || { echo "SLH-DSA address differs in YEW" >&2; exit 1; }
  echo "   FN-DSA-512 and SLH-DSA: same as the sheet"
fi

say "2. a regtest node, the vault upgrade active from block 210"
mkdir -p "$dir/node"
printf 'regtest=1\n' > "$dir/node/ycash.conf"
"$YCASHD" -regtest -datadir="$dir/node" -rpcport="$port" -rpcuser=ypw -rpcpassword=ypw \
  -listen=0 -connect=0 -dnsseed=0 -showmetrics=0 -printtoconsole=0 \
  -i-am-aware-zcashd-will-be-replaced-by-zebrad-and-zallet-in-2025 \
  -allowdeprecated=getnewaddress -allowdeprecated=z_getnewaddress \
  -nuparams=5ba81b19:1 -nuparams=76b809bb:1 -nuparams=6d5b7a31:210 -pqfalcon=1 &
for _ in $(seq 1 120); do cli getblockcount >/dev/null 2>&1 && break; sleep 1; done
cli getblockcount >/dev/null
cli generate 320 >/dev/null
echo "   height $(cli getblockcount), $(cli getnetworkinfo | python3 -c 'import json,sys; print(json.load(sys.stdin)["subversion"])')"

wait_op() { # operation id -> txid
  local id="$1" rc
  [[ "$id" == opid-* ]] || { echo "not an operation id: '$id'" >&2; return 1; }
  for _ in $(seq 1 600); do
    rc=0
    cli z_getoperationresult "[\"$id\"]" | python3 -c '
import json, sys
r = json.load(sys.stdin)
if not r:
    sys.exit(3)
if r[0]["status"] != "success":
    sys.exit("operation failed: " + json.dumps(r[0].get("error")))
print(r[0]["result"]["txid"])' || rc=$?
    [[ $rc == 0 ]] && return 0
    [[ $rc == 3 ]] || return 1
    sleep 1
  done
  echo "operation $id did not finish" >&2; return 1
}
received() { cli getreceivedbyaddress "$1" 1; }

say "3. pay the sheet's addresses from the node's own wallet"
for kind in falcon slh-dsa transparent; do
  cli sendtoaddress "$(field $kind address)" 5 >/dev/null
done
funder="$(cli z_getnewaddress sapling)"
coinbase="$(cli listunspent 101 | python3 -c 'import json,sys; print(json.load(sys.stdin)[0]["address"])')"
op="$(cli z_shieldcoinbase "$coinbase" "$funder" 0.0001 5 | python3 -c 'import json,sys; print(json.load(sys.stdin)["opid"])')"
wait_op "$op" >/dev/null
cli generate 5 >/dev/null
# The wallet scans new blocks for notes in the background: wait until the shielded coin shows.
for _ in $(seq 1 120); do
  python3 -c 'import sys; sys.exit(0 if float(sys.argv[1]) >= 6 else 1)' "$(cli z_getbalance "$funder" 3)" && break
  sleep 1
done
op="$(cli z_sendmany "$funder" "[{\"address\":\"$(field sapling address)\",\"amount\":5}]" 1 null AllowRevealedAmounts)"
wait_op "$op" >/dev/null
cli generate 5 >/dev/null

say "4. import each secret, check the address, spend"
dest="$(cli getnewaddress)"
before="$(received "$dest")"
for kind in falcon slh-dsa sapling transparent; do
  addr="$(field $kind address)"; secret="$(field $kind private_key)"; rpc="$(field $kind import)"
  case "$rpc" in
    z_importpqkey)
      got="$(cli z_importpqkey "$secret" true | python3 -c 'import json,sys; print(json.load(sys.stdin)["address"])')"
      [[ "$got" == "$addr" ]] || { echo "$kind: the node reports $got, the sheet says $addr" >&2; exit 1; } ;;
    z_importkey)
      # The node reports the key's default address; the sheet's is an address of the same key,
      # which the spend below proves.
      cli z_importkey "$secret" yes 0 >/dev/null ;;
    importprivkey)
      got="$(cli importprivkey "$secret" "" true)"
      [[ "$got" == "$addr" ]] || { echo "$kind: the node reports $got, the sheet says $addr" >&2; exit 1; } ;;
  esac
  policy=AllowFullyTransparent; [[ $kind == sapling ]] && policy=AllowRevealedRecipients
  for _ in $(seq 1 120); do
    python3 -c 'import sys; sys.exit(0 if float(sys.argv[1]) >= 5 else 1)' "$(cli z_getbalance "$addr" 1)" && break
    sleep 1
  done
  op="$(cli z_sendmany "$addr" "[{\"address\":\"$dest\",\"amount\":1}]" 1 null $policy)"
  txid="$(wait_op "$op")"
  cli generate 1 >/dev/null
  # The wallet follows the chain in the background: wait until it has seen the block.
  conf=0
  for _ in $(seq 1 60); do
    conf="$(cli gettransaction "$txid" | python3 -c 'import json,sys; print(json.load(sys.stdin)["confirmations"])')"
    [[ "$conf" -ge 1 ]] && break
    sleep 1
  done
  [[ "$conf" -ge 1 ]] || { echo "$kind: the spend $txid did not confirm" >&2; exit 1; }
  echo "   $kind: imported with $rpc, spent in $txid ($conf confirmation)"
done
after="$(received "$dest")"
python3 -c 'import sys; a,b=map(float,sys.argv[1:]); sys.exit(0 if abs(b-a-4.0)<1e-8 else f"the destination received {b-a}, expected 4")' "$before" "$after"

say "round trip ok: four addresses paid, four secrets imported, four spends confirmed"
