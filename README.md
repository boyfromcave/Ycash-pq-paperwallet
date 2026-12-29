# Ycash post-quantum paper wallet

A paper wallet generator for Ycash that runs completely offline. It makes addresses and their
keys on a computer that is not connected to anything, and prints them, with QR codes, so that
the keys never exist on an online machine.

It makes the two kinds of Ycash post-quantum address:

| Signature scheme | Mainnet | Testnet | Regtest |
|---|---|---|---|
| FN-DSA-512 (Falcon) | `sqf…` | `tqf…` | `rqf…` |
| SLH-DSA-SHA2-128s | `sqs…` | `tqs…` | `rqs…` |

and, for completeness, Sapling (`ys1…`) and transparent (`s1…`) addresses, which are not
post-quantum.

**Which one?** FN-DSA-512 for everyday use (small, fast to sign); SLH-DSA for long-term cold
storage (hash functions only, a final NIST standard). Neither has a practical signature limit,
so their keys can live on paper. The third Ycash scheme, Bonsai (`sqb…`), is not offered: a
Bonsai key has a fixed signature budget that its wallet counts before each signature, and paper
cannot keep that count.
The comparison and the reasons: [docs/address-schemes.md](docs/address-schemes.md).

> **Post-quantum addresses are for PQREADY networks**: `ycashd` 6.25 or later, once the upgrade
> is active. **No activation height is set on mainnet yet.** Until it activates there, mainnet
> nodes do not accept payments to a `sqf…` or `sqs…` address. Use testnet or regtest to try
> it; keep mainnet sheets for after the activation.

It comes in two forms that make the same sheets:

- **`ycash-pq-paperwallet`**, a command-line tool: JSON, printable HTML or PDF.
- **`ycash-pq-paperwallet.html`**, one self-contained web page: open the file in a browser,
  generate, print. Nothing is loaded from anywhere.

This is the successor of [yecpaperwallet](https://github.com/ycashfoundation/yecpaperwallet),
the Ycash Sapling paper wallet, rewritten on the key code of
[YEW](https://github.com/boyfromcave/yew), the Ycash wallet. See [Credits](#credits).

## Generating wallets

```
ycash-pq-paperwallet
```

makes one FN-DSA-512 address on mainnet and prints it as JSON. You are asked to type some
random characters; they are mixed with the operating system's randomness. `--help` lists
every option.

A printable sheet with three FN-DSA-512 addresses and one SLH-DSA address:

```
ycash-pq-paperwallet -q 3 -s 1 --format pdf sheet.pdf
ycash-pq-paperwallet -q 3 -s 1 --format html sheet.html
```

The output file holds private keys. It is created readable by you alone, and an existing file
is never overwritten. Print it, then delete it.

### What is on a sheet

- **The recovery phrase** (24 words) on its own page. Every address on the sheet derives from
  it, so the phrase alone restores them all. `--nohd` gives every address its own random
  secret instead, and no phrase.
- **One card per address**: the address as text and QR code, a line to fold or cut at, and
  below it the secret as text and QR code with the command that imports it.

The secret of a post-quantum address is its **key seed**: the scheme number and 48 bytes, as
`<scheme>:<96 hex digits>` (`1` is SLH-DSA-SHA2-128s, `2` is FN-DSA-512). The key itself is
recomputed from the seed, so the secret of an SLH-DSA or FN-DSA key is 98 characters and fits
a small QR code; no expanded key is ever printed.

### Vanity addresses

```
ycash-pq-paperwallet --vanity 3AB --threads 8
```

searches for an FN-DSA-512 address that continues with `3AB` after its first three characters
(`sqf3AB…`); `--vanity-type slh-dsa` searches for an SLH-DSA one. Each further character
multiplies the work by about 58. The characters right after the prefix cannot take every
value (an address is a number in a fixed range); an impossible prefix is refused with the
range that is possible. A vanity address has no recovery phrase.

### A sheet for a phrase you already have

```
ycash-pq-paperwallet --phrase-file phrase.txt -q 2 -s 2 --format pdf sheet.pdf
```

prints the addresses of an existing recovery phrase (a YEW or `yewd` phrase, no passphrase)
without making a new one.

### Options

```
USAGE:
    ycash-pq-paperwallet [FLAGS] [OPTIONS] [output]

FLAGS:
    -n, --nohd                 Give every address its own random secret. Normally one 24-word
                               recovery phrase derives every address on the sheet
        --testnet              Generate testnet addresses (same as --network test)
        --regtest              Generate regtest addresses (same as --network regtest)
        --require-isolation    Stop unless the operating system has cut this process off from
                               the network
        --no-isolation         Do not ask the operating system to cut the network off
    -h, --help                 Print this help
    -V, --version              Print the version

OPTIONS:
    -q, --falcon <N>           Number of FN-DSA-512 (Falcon) addresses, sqf... [default: 1 when no
                               other address is asked for]
    -s, --slh <N>              Number of SLH-DSA-SHA2-128s addresses, sqs... [default: 0]
    -z, --zaddrs <N>           Number of Sapling addresses, ys1... (not post-quantum) [default: 0]
    -t, --taddrs <N>           Number of transparent addresses, s1... (not post-quantum)
                               [default: 0]
    -e, --entropy <STRING>     Additional entropy, mixed with the operating system's. Any random
                               string. Asked for on the terminal when not given
    -f, --format <FORMAT>      Output format [default: json] [possible values: json, html, pdf]
        --network <NETWORK>    main, test or regtest [default: main]
        --vanity <PREFIX>      Search for one post-quantum address that continues with PREFIX
                               after its first three characters (no recovery phrase)
        --vanity-type <TYPE>   falcon or slh-dsa [default: falcon]
        --threads <N>          Threads for the vanity search [default: 1]
        --phrase-file <FILE>   Print the sheet of an existing recovery phrase (a file with the
                               12 to 24 words) instead of making a new one

ARGS:
    <output>    Name of the output file (required for html and pdf; json goes to the terminal
                without it). An existing file is never overwritten.
```

## The offline web page

`ycash-pq-paperwallet.html` is the whole generator in one file: the page, its script, and the
generator compiled to WebAssembly, embedded. Save it, disconnect, open it from the disk, choose
what to make, press **Generate**, then **Print** (or "Save as PDF" in the print dialogue).

What keeps it offline, apart from your network cable:

- The page's Content-Security-Policy forbids every connection and every resource from
  anywhere, and allows exactly one script, named by its SHA-256.
- The WebAssembly module has **no imports at all**. It is handed random bytes by the page
  (the browser's `crypto.getRandomValues`, mixed with what you type and how you move the mouse)
  and returns the sheet. It cannot reach the network, the clock, storage or the page. The page
  checks this before it runs the module and refuses a module that asks for anything.

## Spending from a paper wallet

A paper wallet is spent by importing its secret into a wallet. After that the key has been
on an online machine: move the whole balance and do not reuse the address.

**`ycashd` (6.25 or later), and `yewd`** import single keys. The sheet prints the command for
each address:

```
ycash-cli z_importpqkey "2:<96 hex digits>"     # FN-DSA-512 or SLH-DSA key seed
ycash-cli z_importkey "secret-extended-key-main1…"   # Sapling (ycashd only)
ycash-cli importprivkey "K…"                     # transparent
```

`z_importpqkey` and `importprivkey` work in both. `z_importkey` is `ycashd`'s alone: `yewd`
does not import a single Sapling key (it spends the Sapling account of its own recovery
phrase only). A Sapling address of the sheet is spent with `ycashd`, or with a `yewd` restored
from the sheet's recovery phrase (`-mnemonicfile`), which holds every address of an HD sheet.

`z_importpqkey` answers with the key's address: check that it is the address printed on the
sheet (the same seed under the other scheme is another key with another address). Then send
from the address, for example with `z_sendmany "<address>" '[{"address": "…", "amount": …}]'`.

**YEW** (the mobile and web wallet) restores the whole sheet from the recovery phrase: choose
restore and enter the 24 words, with no passphrase. YEW derives the same keys in the same
order: the sheet's first FN-DSA-512 address is YEW's first post-quantum address, and so on.
YEW does not import a single post-quantum key seed, so a `--nohd` or vanity address is spent
with `ycashd` or `yewd` (a Sapling one with `ycashd`).

**Ycash Yellowback (YED)**: an FN-DSA-512 key also has a YED address (`ybf…`), printed under
its address. It is the same key; the same secret spends both.

### How the keys derive

Everything on an HD sheet comes from the BIP39 seed of the recovery phrase (no passphrase):

| Address | Derivation |
|---|---|
| Post-quantum key `i` of scheme `s` | key seed = HKDF-SHA256(BIP39 seed, info = `"Ycash PQ key"` ‖ `s` ‖ `i` as 4 bytes big-endian), 48 bytes: the node's `DerivePQSeed` |
| Sapling | ZIP-32 `m/32'/347'/0'`; the sheet's Sapling addresses are diversified addresses of that one key |
| Transparent `i` | BIP44 `m/44'/347'/0'/0/i` |

These are YEW's derivations, by construction: this program calls YEW's code for them.

## Using it safely

For a wallet that will hold real funds:

1. **Use an offline computer.** Best is a machine that never goes online again (an old laptop
   booted from a live USB system, with its network hardware off). Copy the release file to it
   on removable media.
2. **Check the file first.** Compare its SHA-256 with the release's `SHA256SUMS`, on the
   machine you downloaded it with. The files can be rebuilt from source and compared
   ([docs/reproducible-builds.md](docs/reproducible-builds.md)).
3. **Add your own entropy** when asked. It is mixed with the operating system's randomness
   and cannot weaken it.
4. **Print on a printer you trust**, connected by cable. Network printers, and many office
   printers, keep copies of what they print.
5. **Delete the output file** after printing, and close the terminal or the browser page. The
   keys should exist on paper only.
6. **Keep the secret half secret.** Fold or cut at the line and store the lower half like
   cash; give out only the address half. Keep the recovery phrase page apart from the cards,
   and consider a second copy in another place: paper burns.
7. **To spend**, import the secret into a wallet, move the whole balance, and stop using that
   address.

### What the program does to stay offline

- **It contains no network code.** Its dependency graph is checked on every change for
  network, TLS, HTTP, async-runtime and database crates, and its sources for network APIs
  (`scripts/check-offline.sh`). The key code is YEW's key layer alone, built without YEW's
  network and storage code.
- **It asks the operating system to cut it off** before any key exists. On Linux it moves
  itself into an empty network namespace; on macOS it enters a sandbox that denies all network
  access. It prints which, or that it could not (some Linux systems forbid it to unprivileged
  programs, and Windows has no equivalent here). `--require-isolation` makes it stop in that
  case. On Linux you can also do it from outside:

  ```
  sudo unshare -n ./ycash-pq-paperwallet -f pdf sheet.pdf
  ```

- **Randomness** comes from the operating system's generator (64 bytes), mixed with your
  entropy by HKDF-SHA256. If the OS generator fails, nothing is generated.

None of this replaces step 1. A computer that is compromised can show you one key and print
another; an offline computer cannot send anything anywhere.

## Building from source

```
git clone https://github.com/boyfromcave/Ycash-pq-paperwallet.git
cd Ycash-pq-paperwallet
cargo build --release --locked -p ycash-pq-paperwallet     # target/release/ycash-pq-paperwallet
scripts/build-web.sh                                        # dist/ycash-pq-paperwallet.html
```

[Rust](https://www.rust-lang.org/tools/install) through `rustup` (the toolchain is pinned in
`rust-toolchain.toml`) and a C compiler. The web page also needs `python3` and a clang with
the wasm32 backend (Linux: the distribution's `clang`; macOS: `brew install llvm`).

The release files are built with `scripts/build-release.sh`, reproducibly:
[docs/reproducible-builds.md](docs/reproducible-builds.md).

### Layout

| Path | What |
|---|---|
| `lib/` | `ycash-pq-paperlib`: entropy, generation over YEW's key layer, QR codes, HTML, PDF, OS isolation |
| `cli/` | `ycash-pq-paperwallet`, the command-line tool |
| `web/` | the WebAssembly module and the page it is embedded in |
| `scripts/` | builds and checks |

**No cryptography is implemented here.** Keys, derivations and address encodings are YEW's
(`yew-core` without its `wallet` feature), pinned by git revision in `Cargo.toml`; FN-DSA-512
is the PQClean Falcon code the node itself uses, SLH-DSA is RustCrypto's `slh-dsa`, both
through YEW. This repository adds the randomness mix, the sheet and its two front ends.

### Tests

```
cargo test --workspace --locked     # unit tests, known-answer vectors, the isolation test
scripts/check-offline.sh            # no network crate, no network API
scripts/test-cli.sh                 # the command-line tool end to end
scripts/build-web.sh && node scripts/test-web.mjs   # the page as a file, the module's vectors
```

- **Known answers**: the node's own post-quantum derivation vectors
  (`lib/tests/vectors/pq_wallet_vectors.json`) and a fixed-entropy sheet
  (`web/tests/web_kat.json`) checked natively and inside the compiled WebAssembly module.
- **Round trip** (`scripts/regtest-roundtrip.sh`, needs a `ycashd` 6.25 binary): on a private
  regtest chain it makes a sheet, pays each address, imports each printed secret into `ycashd`
  and spends from it; with `YEW_CLI` set it also checks that YEW derives the sheet's addresses
  from the phrase.

## Compared with yecpaperwallet

| yecpaperwallet | Here |
|---|---|
| Sapling and transparent addresses | FN-DSA-512 and SLH-DSA addresses first; Sapling and transparent too |
| Mainnet, testnet | Mainnet, testnet, regtest |
| HD seed by default, `--nohd` | A 24-word recovery phrase by default (restores in YEW), `--nohd` |
| Entropy typed by the user, mixed in | The same (`--entropy`, or asked for) |
| JSON, PDF | JSON, PDF, printable HTML |
| Vanity Sapling addresses, `--threads` | Vanity post-quantum addresses, `--threads` |
| Diversified Sapling addresses | The sheet's Sapling addresses are diversified addresses of one key |
| Web page (webpack bundle) | One self-contained HTML file, no bundler |
| Qt desktop application | Not carried over: the offline page is the graphical form |
| `unshare -n` advised | Done by the program itself where the OS allows, and still advised |

## Credits

This program follows the design of
[yecpaperwallet](https://github.com/ycashfoundation/yecpaperwallet) by the Ycash Foundation,
itself the Ycash edition of zecpaperwallet by adityapk00: offline generation, user entropy
mixed into the system's, an address half and a secret half with QR codes, a command-line tool
and a web page. It is a new implementation and shares no source with it; the MIT licence and
its copyright notice are kept in [LICENSE](LICENSE).

## Licence

MIT. See [LICENSE](LICENSE).
