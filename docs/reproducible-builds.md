# Reproducible builds

A paper wallet generator is only as trustworthy as the file you run. The release files can be
rebuilt from this repository and compared byte for byte with the published SHA-256 sums.

## What is fixed

- **The compiler**: `rust-toolchain.toml` pins the Rust toolchain; `rustup` installs it.
- **Every dependency**: `Cargo.lock` is committed and every build uses `--locked`. YEW's key
  layer is pinned by git revision in `Cargo.toml`, its own dependencies by the lock file.
- **The build**: one codegen unit, no incremental state, no debug information, symbols
  stripped (`[profile.release]`).
- **Paths and time**: `scripts/build-release.sh` maps the checkout, the cargo home and the home
  directory out of the output (Rust and C), builds into the repository's own `target/`, and
  nothing in the build reads the clock. On macOS the debug map is kept out of the link, since
  the linker hashes it into the binary's UUID.
- **The page**: `scripts/assemble-page.py` embeds the compiled module and the script into the
  template and writes the script's SHA-256 into the page's Content-Security-Policy. No
  minifier, no bundler, no JavaScript dependency.

## Rebuild

```
git clone https://github.com/boyfromcave/Ycash-pq-paperwallet.git
cd Ycash-pq-paperwallet
git checkout v<version>
scripts/build-release.sh
cat dist/SHA256SUMS
```

Needs `rustup`, `python3`, `node` (for the page test) and a clang with the wasm32 backend
(Linux: the distribution's `clang`; macOS: `brew install llvm`).

## What matches what

- Two builds of the same commit **on the same operating system image, with the same C
  compiler**, are the same bytes, wherever the checkout lives. The release workflow proves it
  on every release: it builds twice, from two checkouts at different paths, and fails if the
  sums differ.
- The offline page holds C code (Falcon, secp256k1) compiled by clang, so a page built with a
  different clang version can differ. The published page is the one built on the Linux runner
  of the release workflow (`ubuntu-24.04`); rebuild it on that image to compare.
- The command-line binaries are per platform and per C toolchain in the same way.

Checked on 2026-12-16: the page and the macOS arm64 binary, built from two directories on one
machine, were identical.
