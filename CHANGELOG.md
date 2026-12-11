# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project
follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- An Android app: the window planner as an APK on each release, for arm64
  tablets and large screens on Android 10 or newer, installed from the release
  rather than an app store. Its plans live in the app's own folder, which a
  computer reaches over USB, and unsaved edits are saved when Android puts the
  app away.

## [1.1.0] - 2026-12-08

### Added

- `.deb` and `.rpm` packages for x86_64 and aarch64 Linux on each release, a
  Homebrew tap and a Scoop bucket.
- A launcher entry and icon on Linux; the window is
  `io.github.slightlyfunnydeal.scotfree` to the desktop.
- `scotfree completions <shell>` and `scotfree man`, which the packages install.
- A build attestation on every release file.

### Changed

- The binaries in the Linux and macOS release files carry no symbol table, so
  they are about a third smaller (`scotfree` 72.5 MB to 48.9 MB on Linux). A
  panic in them prints addresses in its backtrace instead of function names.

## [1.0.0] - 2026-12-07
