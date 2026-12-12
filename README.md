# ScotFree

[![Crate Badge]][Crate] [![CI Badge]][CI] [![Deps Badge]][Deps]
[![License Badge]][License]

A local-first retirement planner for the terminal and the browser.

You describe a household in one plain TOML file - people, accounts and what they
hold, contributions, income, expenses, and the milestones that start and stop
them - and ScotFree projects it year by year under U.S. federal and state income
tax. The same plan runs through many random or historical markets to show how
surely the money lasts, and searches for a better Roth conversion ladder, Social
Security claim ages or withdrawal order, and for the most you could spend. A
scenario is a small file stating only what differs from a base plan, so
alternatives compare side by side.

Everything runs locally; no plan leaves your machine. ScotFree projects your
plan on the assumptions you give it. It doesn't give financial advice.

![The interactive planner opening an example plan: the overview, the year-by-year
ledger, a Monte Carlo run, and an account opened for editing][Demo]

## Requirements

- **Rust 1.97.1** or newer, to build.
- **A terminal.** Truecolor and the kitty keyboard protocol are used where the
  terminal offers them.

## Install

- **Homebrew** (macOS):

  ```sh
  brew install SlightlyFunnyDeal/tap/scotfree
  ```

  `ScotFree.app` is in `$(brew --prefix)/opt/scotfree`; `brew info scotfree`
  says how to put it in `~/Applications`.

- **Scoop** (Windows):

  ```sh
  scoop bucket add slightlyfunnydeal https://github.com/SlightlyFunnyDeal/scoop-bucket
  scoop install scotfree
  ```

- **Debian, Ubuntu, Fedora** and others: a `.deb` or `.rpm` from the
  [releases page][Releases], for x86_64 or aarch64. Each needs glibc 2.35 or
  newer and does not update itself; install a newer one over it.

  ```sh
  curl -LO https://github.com/SlightlyFunnyDeal/scotfree/releases/latest/download/scotfree-x86_64-unknown-linux-gnu.deb
  sudo apt install ./scotfree-x86_64-unknown-linux-gnu.deb
  ```

- **Android** 10 or newer, on arm64: `scotfree-x.y.z-android-arm64.apk` from the
  [releases page][Releases], which is `scotfree-desktop` as an app. It is for
  tablets and large screens in landscape, ideally with a keyboard; on a phone or
  in portrait it says the window is too small. Open the APK on the device and
  let the browser or file manager install unknown apps when Android asks. It is
  not on Google Play and needs no Google account. A newer APK installs over it,
  or [Obtainium](https://obtainium.imranr.dev), given this repository, installs
  each release as it comes.

  Plans live in `Android/data/io.github.slightlyfunnydeal.scotfree/files/plans`,
  which a computer reaches over USB. Edits are saved when the app is put away.
  Uninstalling the app deletes that folder, and the plans in it, so copy them
  out first.

- **cargo-binstall** (Linux and Windows), which fetches the release archive; on
  macOS use Homebrew:

  ```sh
  cargo binstall scotfree
  ```

- **Cargo**, which builds it:

  ```sh
  cargo install --locked scotfree
  ```

Or download a prebuilt archive from the [releases page][Releases]. Each holds
the `scotfree` command and the `scotfree-desktop` window:

- Linux, x86_64 or aarch64, as a tarball:

  ```sh
  curl -LO https://github.com/SlightlyFunnyDeal/scotfree/releases/latest/download/scotfree-x86_64-unknown-linux-gnu.tar.gz
  tar xzf scotfree-x86_64-unknown-linux-gnu.tar.gz
  ```

  The binaries are inside the `scotfree-x86_64-unknown-linux-gnu/` directory it
  unpacks to.

- Windows, x86_64, as `scotfree-x86_64-pc-windows-msvc.zip`: unzip it and open
  `scotfree-desktop.exe`. The executable is not signed, so the first run shows
  SmartScreen's warning; choose "More info", then "Run anyway".

- macOS, Apple silicon or Intel, as `scotfree-universal-apple-darwin.zip`: unzip
  it and open `ScotFree.app`. The app is not notarized, so the first open is
  refused; open System Settings, Privacy & Security, and choose "Open Anyway"
  beside the refusal, then open the app again.

Every file on a release carries a build attestation, which
`gh attestation verify <file> -R SlightlyFunnyDeal/scotfree` checks against the
workflow that built it.

## Usage

### Interactive planner

```sh
scotfree tui examples/
```

Opens a plan, a scenario, or a directory to pick one from. With no plan, a short
form builds a first one from the household's basics. The
[example
plans][Examples]
are invented households, from a first job to a retired couple, to try it on from
a clone of the repository.

### Settings

The planner keeps its settings in `config.toml`, in `~/.config/scotfree/` or
under `$XDG_CONFIG_HOME` where that is set. It writes the file itself when
`theme` or `motion` is run from the `:` command palette, and all of it can be
written by hand:

```toml
[tui]
motion = "reduced" # or "full", or "off"

[tui.theme]
name = "gruvbox" # a theme, or a family that follows a light or dark terminal
accent = "#fabd2f" # any role of a theme, painted over it

[tui.keys]
save = "ctrl-w" # a command as the palette lists it, and the keys it answers to
```

A theme of your own is a file in `themes/` beside `config.toml`, named by its
file name and chosen like any other. `scotfree theme list` names every theme
there is, and `scotfree theme dump` prints one to start from:

```sh
mkdir -p ~/.config/scotfree/themes
scotfree theme dump nord > ~/.config/scotfree/themes/mine.toml
```

The theme picker reads that directory again each time it opens, so a theme being
written is tried on without leaving the planner.

A `[tui.keys]` entry replaces the command's keys whole: an empty list leaves it
with none, still run from the palette, and the first key stated is the one
shown. A key is spelled as the key row shows it - `ctrl-`, `alt-` and `shift-`
ahead of a character or a name such as `esc`, `space`, `tab`, `enter`, `up`,
`pageup` or `f1` - and a shifted character as itself, `G` rather than `shift-g`.

### In a browser

The web app at <https://slightlyfunnydeal.github.io/scotfree/>, published with
each release, is the planner for a phone or a desktop browser: the overview, the
year-by-year ledger, plans compared side by side, the searches, the market runs
and the tax tables, and every part of a plan edited in a form. It is tested in
Chromium, Firefox and WebKit, at desktop and phone sizes. After one visit every
page works offline, and the browser can install it as an app. Plans are kept in
the browser's own storage and never leave it unless downloaded; clearing the
browser's site data deletes them. To build and serve it yourself, with the
`wasm32-unknown-unknown` target, `wasm-bindgen-cli` at the version `Cargo.lock`
holds, [binaryen](https://github.com/WebAssembly/binaryen)'s `wasm-opt` and Node
26 installed:

```sh
cd web
npm ci
npm run dev
```

### Command line

| command           | what it does                                                          |
| ----------------- | --------------------------------------------------------------------- |
| `validate`        | Check a plan for schema and consistency errors                        |
| `project`         | Print the year-by-year ledger, as a table or JSON                     |
| `actions`         | List one year's to-dos: conversions, RMDs, and more                   |
| `compare`         | Compare plans or scenarios side by side                               |
| `optimize`        | Search conversions, claims, withdrawals, spending or a retirement age |
| `monte-carlo`     | Run the plan through many random markets                              |
| `historical`      | Run the plan from every historical start year                         |
| `import-earnings` | Record an ssa.gov earnings statement on a person                      |
| `estimate`        | Propose the plan's expenses from a bank's exports                     |
| `tui`             | Open the interactive planner                                          |
| `theme`           | List the planner's themes, or print one to copy                       |
| `mcp`             | Serve plans to AI agents over stdio                                   |
| `completions`     | Print the command line's completions for a shell                      |
| `man`             | Print the command line's man page                                     |

`scotfree <command> --help` lists each command's options. From a clone of the
repository:

```sh
scotfree project examples/starter.toml
scotfree compare examples/early-retiree.toml examples/early-retiree-no-ladder.toml
scotfree monte-carlo examples/market-mix.toml
```

### AI agents

`scotfree mcp` serves the same tools over the Model Context Protocol, sandboxed
to one directory of plans, with a schema reference for writing them. Register it
with an MCP client:

```json
{
  "mcpServers": {
    "scotfree": {
      "command": "scotfree",
      "args": ["mcp", "--dir", "/path/to/plans"]
    }
  }
}
```

## Status

ScotFree follows Semantic Versioning: a change that breaks a plan or scenario
file, a command or flag, or one of the agent server's tools comes in a new major
version. The library inside is private and makes no such promise.
[CHANGELOG.md][Changelog] records every change. Tax law is embedded for 2026 and
2027; later years are extended by inflation, and `--tax-dir` adds parameter
files for others. [ARCHITECTURE.md][Architecture] describes how the system fits
together.

## Contributing

Changes arrive as pull requests. [CONTRIBUTING.md][Contributing] lists the
setup, the checks to run before opening one, and how commits are written.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE][Apache])
- MIT license ([LICENSE-MIT][MIT])

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in the work by you, as defined in the Apache-2.0 license, shall be
dual licensed as above, without any additional terms or conditions.

[Crate]: https://crates.io/crates/scotfree
[Crate Badge]:
  https://img.shields.io/crates/v/scotfree?logo=rust&style=flat-square&color=E05D44
[CI]: https://github.com/SlightlyFunnyDeal/scotfree/actions/workflows/ci.yml
[CI Badge]:
  https://img.shields.io/github/actions/workflow/status/SlightlyFunnyDeal/scotfree/ci.yml?style=flat-square&logo=github
[Deps]: https://deps.rs/repo/github/SlightlyFunnyDeal/scotfree
[Deps Badge]:
  https://deps.rs/repo/github/SlightlyFunnyDeal/scotfree/status.svg?style=flat-square
[License]: #license
[License Badge]:
  https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue?style=flat-square
[Demo]:
  https://raw.githubusercontent.com/SlightlyFunnyDeal/scotfree/HEAD/assets/demo.gif
[Releases]: https://github.com/SlightlyFunnyDeal/scotfree/releases
[Examples]:
  https://github.com/SlightlyFunnyDeal/scotfree/blob/HEAD/examples/README.md
[Changelog]:
  https://github.com/SlightlyFunnyDeal/scotfree/blob/HEAD/CHANGELOG.md
[Architecture]:
  https://github.com/SlightlyFunnyDeal/scotfree/blob/HEAD/ARCHITECTURE.md
[Contributing]:
  https://github.com/SlightlyFunnyDeal/scotfree/blob/HEAD/CONTRIBUTING.md
[Apache]: https://github.com/SlightlyFunnyDeal/scotfree/blob/HEAD/LICENSE-APACHE
[MIT]: https://github.com/SlightlyFunnyDeal/scotfree/blob/HEAD/LICENSE-MIT
