//! A local-first retirement planner: the engine that projects a plan, the
//! client every interface shares over it, and the interfaces - the command
//! line, the planner in a terminal or a window, the agent server, and the
//! web app's bindings. A library only for the package's own binaries; it
//! makes no promise of a stable API.
// What only the native interfaces use is unused on wasm32.
#[cfg_attr(target_arch = "wasm32", allow(dead_code, unused_imports))]
mod client;
#[cfg_attr(target_arch = "wasm32", allow(dead_code, unused_imports))]
mod engine;
mod js;

#[cfg(not(target_arch = "wasm32"))]
mod cli;
#[cfg(not(target_arch = "wasm32"))]
mod mcp;
#[cfg(not(target_arch = "wasm32"))]
mod tui;

#[cfg(not(target_arch = "wasm32"))]
pub use cli::{Command, run as run_cli};
#[cfg(not(target_arch = "wasm32"))]
pub use mcp::{McpArgs, run as run_mcp};
#[cfg(not(target_arch = "wasm32"))]
pub use tui::desktop::{DesktopArgs, run as run_desktop};
#[cfg(not(target_arch = "wasm32"))]
pub use tui::terminal::{ThemeArgs, TuiArgs, run as run_terminal, run_theme};
