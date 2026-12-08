# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project
follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `.deb` and `.rpm` packages for x86_64 and aarch64 Linux on each release, and a
  Homebrew tap, a Scoop bucket and the AUR's `scotfree-bin`.
- A launcher entry and icon on Linux; the window is
  `io.github.slightlyfunnydeal.scotfree` to the desktop.
- `scotfree completions <shell>` and `scotfree man`, which the packages install.
- A build attestation on every release file.

### Changed

- The binaries in the Linux and macOS release files carry no symbol table, so
  they are about a third smaller (`scotfree` 72.5 MB to 48.9 MB on Linux). A
  panic in them prints addresses in its backtrace instead of function names.

## [1.0.0] - 2026-12-07
