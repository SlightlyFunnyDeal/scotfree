//! Retirement planning application for the terminal.

use clap::{CommandFactory as _, FromArgMatches as _, Parser, Subcommand};
use scotfree::{McpArgs, ThemeArgs, TuiArgs};

#[derive(Parser)]
#[command(
    name = env!("CARGO_BIN_NAME"),
    version,
    about = "Retirement planning application for the terminal.",
    arg_required_else_help = true
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    #[command(flatten)]
    Cli(scotfree::Command),
    /// Open the interactive planner for a plan or scenario.
    Tui(TuiArgs),
    /// List the planner's themes, or print one to start your own from.
    Theme(ThemeArgs),
    /// Serve plans to AI agents over the Model Context Protocol on stdio.
    Mcp(McpArgs),
}

/// The order `--help` lists the commands in, which the modules they come
/// from do not decide.
const HELP_ORDER: [&str; 11] = [
    "validate",
    "project",
    "actions",
    "compare",
    "tui",
    "theme",
    "optimize",
    "monte-carlo",
    "historical",
    "import-earnings",
    "mcp",
];

fn command_line() -> clap::Command {
    HELP_ORDER
        .iter()
        .enumerate()
        .fold(Cli::command(), |command, (place, name)| {
            command.mut_subcommand(name, |sub| sub.display_order(place))
        })
}

fn main() -> anyhow::Result<()> {
    let cli =
        Cli::from_arg_matches(&command_line().get_matches()).unwrap_or_else(|error| error.exit());
    match cli.command {
        Command::Cli(command) => scotfree::run_cli(&command),
        Command::Tui(args) => scotfree::run_terminal(&args),
        Command::Theme(args) => scotfree::run_theme(&args),
        Command::Mcp(args) => scotfree::run_mcp(&args),
    }
}
