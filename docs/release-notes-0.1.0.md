# Ycash post-quantum paper wallet 0.1.0

The first release. A paper wallet generator for Ycash post-quantum addresses that runs
offline, as a command-line tool and as one self-contained web page.

Post-quantum addresses are for PQREADY networks: `ycashd` 6.25 or later, once the upgrade is
active. No activation height is set on mainnet yet. Do not send mainnet funds to a `sqf…` or
`sqs…` address before the upgrade activates there.

## What it makes

- FN-DSA-512 (Falcon) addresses, `sqf…` (testnet `tqf…`, regtest `rqf…`), and SLH-DSA-SHA2-128s
  addresses, `sqs…` (`tqs…`, `rqs…`); also Sapling (`ys1…`) and transparent (`s1…`) addresses.
- One 24-word recovery phrase for the whole sheet (the default), or a separate secret per
  address (`--nohd`).
- JSON, printable HTML and PDF, with QR codes for every address and every secret.
- Vanity post-quantum addresses, on several threads.

## How to check the files

`SHA256SUMS` lists the files of this release. Rebuild them from the tag with
`scripts/build-release.sh` (`docs/reproducible-builds.md`).

## Tested with

- `ycashd` 6.25.0-beta6 on regtest: each kind of address paid, its printed secret imported
  (`z_importpqkey`, `z_importkey`, `importprivkey`) and spent (`scripts/regtest-roundtrip.sh`).
- YEW (`yew-cli`): derives the sheet's post-quantum addresses from the sheet's recovery phrase.

## Known limits

- YEW (the app) and `yew-cli` restore a sheet from its recovery phrase; they do not import a
  single post-quantum key seed. `ycashd` and `yewd` do (`z_importpqkey`).
- The spend in YEW against a live server has not been run for this release.
- The release files are not signed.
