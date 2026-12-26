# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project
follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [1.3.0] - 2026-12-26

### Added

- State income tax for the 36 states left and the District of Columbia, so a
  plan can be lived in any state. Each has its 2026 brackets, deductions and
  credits, what it leaves untaxed of pensions, withdrawals, Social Security and
  long-term gains, at what age and up to what income, and the later rates its
  law has already set. Later years grow with the plan's inflation, except the
  amounts a state's law fixes. City and county income taxes are not included,
  and `describe_schema` lists what is not modeled for each state.
- A pension can name up to four states that do not tax it, as many do their own
  public pensions: `state_exempt = ["ny"]` in the plan file, or "Untaxed in" on
  its form. It is still taxed by any other state you move to.
- A state's table in your own tax files can cap what it leaves untaxed, lose it
  as income rises, and tax gains at rates of their own. A year's tax tables, in
  the planner and the web app, show each of these.

### Changed

- The new-plan questions offer every state. "None, federal tax only" is the
  answer that leaves state tax out.
- In the web app, a residency's state is picked from a list, not typed.
- The agent server's `tax_parameters` returns every state's table, so its reply
  is longer.

## [1.2.0] - 2026-12-22

### Added

- An Android app: the window planner as an APK on each release, for arm64
  tablets and large screens on Android 10 or newer, installed from the release
  rather than an app store. Its plans live in the app's own folder, which a
  computer reaches over USB, and unsaved edits are saved when Android puts the
  app away.
- A new plan is made one question at a time, in the web app and in the terminal
  and window planner. A first visit, or a planner opened on a folder with no
  plan, opens on a welcome saying what ScotFree does and offering three ways to
  a plan: answer the questions, start from an example, or open a plan file. The
  questions run through basics, accounts, income, Social Security and spending,
  then a page to check the answers, then the plan's headline figures and the
  tools to try next. Changing an answer on the check asks whatever it adds, such
  as a partner's questions. The planner asks before quitting loses the answers.
- The new-plan questions ask the state you live in, which kinds of account you
  hold and each balance, what you save at work and your employer's match, a
  pension, and your spending as one total or by category. Your Social Security
  statement from ssa.gov can be read in during the questions, and it sets your
  earnings record and birth date. On Android, the question says how to copy the
  statement into the plans folder first.

### Changed

- In the terminal, the button that goes on (Continue, Apply, Create) is filled
  with the theme's accent, as it is in the window, and with the text colour
  while the keyboard is on it.
- A form in the terminal planner keeps a blank column inside each side of its
  frame.

### Fixed

- Space ticks a box and opens a pick in the window planner, as it does in the
  terminal.
- A planner window too small to draw in says so in pixels, with the size it
  needs and the size it has, instead of calling itself a terminal and counting
  cells.
- The window planner draws the Tab key in its hints, the arrow on a dropdown,
  the mark on a sorted column and the arrows of a scroll bar, all of which it
  left blank.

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
