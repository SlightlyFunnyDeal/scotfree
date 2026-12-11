# ScotFree Architecture

This is the spec ScotFree is built toward: what the program does, how it is
divided, and the rules every change keeps. It describes the intended design; the
code is the reference for how a mechanism works. It changes only when a layer,
an interface or one of the rules below is added or removed, or when a claim in
it stops being true.

## Purpose

ScotFree is a retirement planner that runs on the user's own machine. The user
keeps one plain TOML file describing a household: its people, accounts and what
they hold, contributions, income, expenses, and the milestones that start and
stop them. ScotFree projects that plan year by year under U.S. federal tax law
and the tax of the state the household lives in, runs it through many random or
historical markets to show how surely the money lasts, and searches for better
choices: a Roth conversion ladder, Social Security claim ages, a withdrawal
order, the most the plan could spend, and the earliest age someone could retire.

The same plan can be opened from a command line, an interactive planner in a
terminal or a window, on a desktop or an Android tablet, an agent server, or a
web app in the browser.

### Non-goals

- A service. There are no accounts, no server and no sync. Plans stay on the
  user's disk or in their browser's storage.
- Advice. The program is a model of the plan it is given.
- A rule language in the plan file. Timing is a closed set of triggers, and tax
  formulas live in code.
- Other countries' tax law, and languages other than English.
- A library for other programs. The library exists for the package's own
  binaries and makes no promise of a stable API.

## Layers

One Cargo package, `scotfree`, holds a private library and two binaries. The
Android app is the library itself, built as the shared library Android's
`NativeActivity` loads, around the window planner. The web app lives beside it
in `web/`.

| module   | owns                                                          |
| -------- | ------------------------------------------------------------- |
| `engine` | the plan schema and validation, tax tables and formulas, the  |
|          | projection, markets, searches, statement and bank imports     |
| `client` | what every interface shares: the words a plan is said in,     |
|          | forms, the draft and its history, files, and each page's text |
| `cli`    | the command line's commands                                   |
| `tui`    | the interactive planner, drawn in a terminal or a window      |
| `mcp`    | the agent server over the Model Context Protocol              |
| `js`     | the engine and client as WebAssembly bindings for `web/`      |

```mermaid
flowchart LR
    engine["engine"]
    client["client"]
    cli["cli"]
    tui["tui"]
    mcp["mcp"]
    js["js"]
    web["web/ (React)"]
    scotfree(["scotfree"])
    desktop(["scotfree-desktop"])

    client --> engine
    cli --> client
    tui --> client
    mcp --> client
    js --> client
    web --> js
    scotfree -.-> cli
    scotfree -.-> tui
    scotfree -.-> mcp
    desktop -.-> tui
```

Dependencies point one way: an interface uses the client, the client uses the
engine, and nothing points back. No interface uses another. A native build
compiles every module. A browser build compiles `engine`, `client` and `js`
alone, so code there may name a native-only crate only behind a native-target
gate, or the browser build fails.

Embedded data lives in `data/`: the tax tables by year, the market history, the
themes and the window's font. The example plans a new plan can start from are
the ones in `examples/`. The user can override the tax tables, the market
history, the spending patterns and the themes with files in their own
directories.

## Plans, scenarios and projections

A plan is a TOML file. Every item in a list carries an `id`. Amounts are entered
as annual today's dollars, and each item says how it escalates. The engine
computes in nominal dollars and carries a deflator, so every figure can be read
in either basis.

A scenario is a TOML file that names a `base` and states only what differs from
it. Items are matched by `id`; a field stated replaces the base's whole, markers
delete or substitute an item, and an item that matches nothing is added and must
be valid on its own. A base may itself be a scenario, and the chain resolves
bottom-up with cycles refused. Every surface accepts a scenario wherever it
accepts a plan. The engine follows the chain through a reader the surface hands
it, and each surface decides where a base's path points: beside the referring
file on the command line, inside the served directory for agents, and into the
browser's storage in the web app.

Validation is the boundary. It checks the schema, the references between items,
and what only the tax tables know, such as whether a state is modeled for every
year the household lives there. Every surface validates before it projects, and
the engine trusts a valid plan. What the law limits year by year, such as what
may be paid into an account, the projection applies and reports.

A projection walks the plan through one market: each year's return on each asset
class and that year's inflation. The plan's own market is each class's mean
return and the plan's inflation, every year. Monte Carlo and historical runs
walk the same plan through many markets and keep of each run whether the money
lasted, what it ended with, when it first ran short and by how much, and its net
worth by year. Each projected year records the actions the engine took, so any
surface can say what to do in that year without working it out again.

A search projects each candidate plan in full, tax and all. The ladder, claim
and order searches rank what they find by what the household ends with; the
spending ceiling finds the most the plan could spend, and the retirement search
the earliest age that lasts. Each answers with a scenario overlay that turns the
plan into the plan with the answer taken.

## Interfaces

`scotfree` is the command line: `validate`, `project`, `actions`, `compare`,
`optimize`, `monte-carlo`, `historical`, `import-earnings` and `estimate`, plus
`tui` for the planner in a terminal, `theme` for its themes, `mcp` for the agent
server, and `completions` and `man` for its shell completions and man page.
`scotfree-desktop` opens the same planner in a window, and the Android app opens
it full screen over a plans folder of its own.

The planner is a plurimus app. Its pages, forms and commands are shared, and a
skin draws them as terminal cells or as window pixels. It has five tabs:
Overview, Ledger, Compare, Tools and Plan. Viewing and editing are separate: a
page shows the projection, and one item at a time is edited in a form over it,
applied whole as one step of an undoable history. Searches run beside the
frames, on threads of their own.

The agent server offers the same operations as tools over plan files in one
directory, which it never leaves, plus a tax-table lookup and a schema
reference.

The web app is a React page over the `js` bindings. It keeps plan files in the
browser's storage, runs each search in a Web Worker, and works offline after one
visit. TypeScript types for every value that crosses the boundary are generated
from the Rust types into `web/wasm/bindings`.

## Rules

1. **Logic never depends on UI.** Computing lives in `engine`. Saying it lives
   in `client`. An interface only draws what the client says and acts through
   it.
2. **Tax values are data, tax rules are code.** Brackets, limits and thresholds
   are tables in `data/tax`, extended past their last year by inflation. The
   formulas that read them are Rust.
3. **The engine is deterministic.** It reads no plan file, no clock and no
   environment. Given a plan, tax tables and a market, a projection is the same
   every time, and a saved seed draws the same random markets. Its one read of
   its own is a tax-table directory a caller names; a plan's files reach it
   through a reader the caller hands it.
4. **A vocabulary is stated once.** The engine states each closed set a plan may
   use: kinds, statuses, triggers, places. The client states the words each is
   shown in. No interface restates either.
5. **Every write is validated and canonical.** A plan or scenario is written
   only if it validates, and always as canonical TOML. Where a scenario is
   saved, it is saved as an overlay over its base, keeping what it stated that
   still holds.
6. **A search answers with a scenario.** Every optimizer emits the overlay that
   applies its answer, so the answer can be compared, saved or taken like any
   other edit.
7. **The library is private.** Its modules are private to the package, and only
   what the two binaries call is public, so the compiler reports any item
   nothing uses.

## Testing

Unit tests live beside the code. The engine's projection tests are one test
module, `src/engine/tests`, and the binaries are tested as processes in one
integration test, `tests/binary`. The planner's frames are snapshot tests, drawn
headlessly and compared with the frames committed beside them. The schema
reference's worked example is validated by the suite. The TypeScript bindings
are regenerated by the tests, and CI fails if they differ from what is
committed.

CI runs formatting, clippy and rustdoc with warnings denied, the tests, the
browser build with its dependency and module checks, clippy for the Android
library, the minimum Rust version and minimal dependency versions, the published
package, typos, markdown formatting, cargo-deny, unused dependencies and the
workflows' own security, and once a day besides. The web app has its own unit
tests, and a browser suite runs every page in Chromium, Firefox and WebKit and
checks each against WCAG 2.1 A and AA in Chromium. A release starts the APK it
built in an Android emulator and publishes nothing until it stays up.
