# Contributing

This page lists what a change needs before it can be merged.

## Before you start

[ARCHITECTURE.md](ARCHITECTURE.md) describes what ScotFree is meant to be: its
purpose, non-goals, layers, and the rules every change follows. If your change
breaks one of those rules, adds a layer or an interface, or touches tax law,
open an issue or a draft pull request to discuss it before you build it. A tax
figure belongs in `data/tax`, cited to the statute or the revenue department's
own document; the formula that reads it is Rust.

## Setup

- Rustup installs the toolchain pinned in `rust-toolchain.toml`, with the
  `wasm32-unknown-unknown` target, on your first build. The minimum-Rust check
  also needs `rustup toolchain install 1.97.1`.
- The web app needs the tools the README's
  [In a browser](README.md#in-a-browser) section lists. Install its packages
  with `npm ci --prefix web`.
- Optionally, run `git config core.hooksPath .githooks` to format staged
  markdown with the biome `web/` pins when you commit.

## Checks

CI runs these commands. Run them before you ask for review:

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo insta test --all-features --unreferenced reject --test-runner cargo-test
git diff --exit-code web/wasm/bindings
RUSTDOCFLAGS="-D warnings" cargo doc --all-features --no-deps

cargo clippy --lib --target wasm32-unknown-unknown -- -D warnings
set -o pipefail; cargo tree -e normal --target wasm32-unknown-unknown | { ! grep -E 'bevy|plurimus|clap|rmcp|tokio|etcetera'; }
! git grep -nE 'crate::(tui|cli|mcp|js)\b' -- src/engine src/client
! git grep -nE 'crate::client\b' -- src/engine

cargo +1.97.1 check --all-features

cargo ndk -t arm64-v8a clippy --lib -- -D warnings

web/node_modules/.bin/biome format .
typos
cargo deny check
cargo shear --deny-warnings
cargo publish --dry-run --locked
zizmor .github
```

Besides rustup, you need `cargo-insta`, `typos-cli`, `cargo-deny`, `cargo-shear`
and [zizmor](https://docs.zizmor.sh). The `cargo ndk` line needs `cargo-ndk`,
`rustup target add aarch64-linux-android` and the Android NDK in
`ANDROID_NDK_HOME`. The `cargo tree` line checks that the browser build pulls in
none of the native interfaces' dependencies, and the two `git grep` lines that
no layer reaches one above it. The dry run builds the crate from its package
alone: cargo cannot read this repository's SHA-256 history, so `include` in
`Cargo.toml` decides what ships. CI also resolves the direct dependencies at
their lowest allowed versions, runs daily, and reports test coverage without
failing on it; `cargo cov` prints the same summary (it needs `cargo-llvm-cov`).

If you change `web/` or anything that crosses into it, run the web app's own
checks too:

```sh
cd web
npm run check
npm run build
npm test
npm run e2e
```

To run the Android app, `android/build.sh` builds the APK into `target/android/`
with the SDK in `ANDROID_HOME` (build-tools and a platform) and signs it with a
throwaway key. An x86_64 `google_apis` emulator image runs the arm64 app through
its translation, and `android/smoke.sh` installs and starts it there:

```sh
sdkmanager "system-images;android-35;google_apis;x86_64"
avdmanager create avd -n tablet -d pixel_tablet -k "system-images;android-35;google_apis;x86_64"
emulator -avd tablet &
android/build.sh && android/smoke.sh target/android/scotfree.apk
```

The planner's frames are snapshot tests: `cargo insta review` shows a changed
frame. A change in behaviour needs a test that fails without it.

## Commits and pull requests

Open one pull request per change. Pull requests are squash-merged, so the title
and description become the commit message on `main`.

Write the title as a
[conventional commit](https://www.conventionalcommits.org/):
`<type>(<scope>): <subject>`, where the type is one of `feat`, `fix`, `docs`,
`style`, `refactor`, `perf`, `test`, `chore`, `build` or `ci`.

If users will notice the change, add an entry to [CHANGELOG.md](CHANGELOG.md)
under `[Unreleased]`, in
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) form, saying what the
software now does differently. If your change alters an entry that hasn't been
released yet, edit that entry instead of adding one.

A pull request merges once the checks pass and every review conversation is
resolved. The maintainer merges it, squashed into one commit.

## License

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in the work by you, as defined in the Apache-2.0 license, shall be
dual licensed as in the [README](README.md#license), without any additional
terms or conditions.
