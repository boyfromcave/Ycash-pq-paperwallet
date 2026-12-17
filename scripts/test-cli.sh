#!/usr/bin/env bash
# Copyright (c) 2026 The Ycash developers
# Distributed under the MIT software license, see the accompanying
# file LICENSE or https://www.opensource.org/licenses/mit-license.php .
#
# The command-line tool, end to end, as a user runs it: every output format, the prefixes of
# every network, no overwrite, and a sheet rebuilt from its own recovery phrase.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$here"
cargo build --locked -p ycash-pq-paperwallet
bin="${CARGO_TARGET_DIR:-$here/target}/debug/ycash-pq-paperwallet"
dir="$(mktemp -d "${TMPDIR:-/tmp}/ypw-cli.XXXXXX")"
trap 'rm -r "$dir"' EXIT
get() { python3 -c 'import json,sys; d=json.load(open(sys.argv[1])); print(eval(sys.argv[2]))' "$@"; }

"$bin" --version | grep -q '^ycash-pq-paperwallet [0-9]'
"$bin" --help | grep -q 'PQREADY'

# The default: one FN-DSA-512 address on mainnet, HD, JSON on the terminal.
"$bin" -e "test entropy" > "$dir/default.json"
[[ "$(get "$dir/default.json" 'len(d["addresses"])')" == 1 ]]
[[ "$(get "$dir/default.json" 'd["addresses"][0]["address"][:3]')" == sqf ]]
[[ "$(get "$dir/default.json" 'len(d["recovery_phrase"].split())')" == 24 ]]

# Every kind, every network, with and without HD.
for net in main:sqf:sqs test:tqf:tqs regtest:rqf:rqs; do
  IFS=: read -r name f s <<<"$net"
  for hd in "" "--nohd"; do
    out="$dir/$name$hd.json"
    "$bin" --network "$name" $hd -e x -q 2 -s 1 -z 1 -t 1 "$out"
    [[ "$(get "$out" '" ".join(a["address"][:3] for a in d["addresses"][:3])')" == "$f $f $s" ]]
    [[ "$(get "$out" 'len(d["addresses"])')" == 5 ]]
    [[ "$(get "$out" 'd["recovery_phrase"] is None')" == "$([[ -n $hd ]] && echo True || echo False)" ]]
    [[ "$(stat -c %a "$out" 2>/dev/null || stat -f %Lp "$out")" == 600 ]]
  done
done

# An existing file is never overwritten.
if "$bin" -e x "$dir/main.json" 2>/dev/null; then echo "overwrote a file" >&2; exit 1; fi

# The phrase of a sheet rebuilds the sheet (addresses and secrets), in every format.
get "$dir/main.json" 'd["recovery_phrase"]' > "$dir/phrase.txt"
"$bin" --phrase-file "$dir/phrase.txt" -q 2 -s 1 -z 1 -t 1 "$dir/again.json"
[[ "$(get "$dir/main.json" 'd["addresses"]')" == "$(get "$dir/again.json" 'd["addresses"]')" ]]
"$bin" --phrase-file "$dir/phrase.txt" -q 2 -s 1 -z 1 -t 1 -f html "$dir/sheet.html"
"$bin" --phrase-file "$dir/phrase.txt" -q 2 -s 1 -z 1 -t 1 -f pdf "$dir/sheet.pdf"
head -c 8 "$dir/sheet.pdf" | grep -q '%PDF-1.4'
for i in 0 1 2 3 4; do
  a="$(get "$dir/main.json" "d['addresses'][$i]['address']")"
  grep -q "$a" "$dir/sheet.html"
  grep -q "${a:0:40}" "$dir/sheet.pdf"
done
# html and pdf need a file name; bad input is refused.
for bad in "-f pdf" "-f html" "-q x" "--network mars" "--vanity 0" "-q 0" "--bogus"; do
  if "$bin" -e x $bad >/dev/null 2>&1; then echo "accepted: $bad" >&2; exit 1; fi
done

# A vanity address (one character: a handful of keys), without a phrase.
c="$(get "$dir/regtest.json" 'd["addresses"][0]["address"][3]')"
"$bin" --regtest -e x --vanity "$c" --threads 2 "$dir/vanity.json"
[[ "$(get "$dir/vanity.json" 'd["addresses"][0]["address"][:4]')" == "rqf$c" ]]
[[ "$(get "$dir/vanity.json" 'd["recovery_phrase"]')" == None ]]
echo "test-cli: ok"
