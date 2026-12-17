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
- **The C compiler of the page**: the offline page holds C code (Falcon, secp256k1), and
  different clang versions compile it to different bytes. `scripts/build-release.sh` therefore
  compiles it with one pinned clang, the WebAssembly project's wasi-sdk 35.0 (LLVM 23.1.6),
  which `scripts/fetch-wasm-clang.sh` downloads into `.toolchain/` and checks against a
  SHA-256 written in the script. The machine's own clang is not used for the page.
- **The host name of the page's build**: cargo hashes the compiler's version text, which names
  the machine it runs on, into every symbol name, so a module built on macOS and one built on
  Linux were ordered differently although neither holds host code. For the page's build,
  `scripts/rustc-one-host.sh` stands in front of the compiler and answers the version question
  with one host name everywhere; every other call goes to the real compiler unchanged.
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

Needs `rustup`, `python3`, `node` (for the page test), `curl` (the first build downloads the
pinned clang from the wasi-sdk release on GitHub, about 190 MB) and the machine's C compiler
(for the command-line tool).

## What matches what

- Two builds of the same commit **on the same operating system image, with the same C
  compiler**, are the same bytes, wherever the checkout lives. The release workflow proves it
  on every release: it builds twice, from two checkouts at different paths, and fails if the
  sums differ.
- **The offline page is the same bytes on every operating system.** Build it on Linux or on
  macOS, x86_64 or arm64: `ycash-pq-paperwallet.html` has the published SHA-256. The release
  workflow builds it on a Linux and on a macOS machine and fails if the two pages differ.
- The command-line binaries are per platform, and hold C code compiled by the machine's own
  compiler: rebuild one on the image the release workflow used (`ubuntu-24.04`, `macos-26`) to
  compare.

Checked on 2026-12-16: the page and the macOS arm64 binary, built from two directories on one
machine, were identical.
