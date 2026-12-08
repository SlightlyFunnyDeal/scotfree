//! Retirement planning application for the terminal.

use std::io;

use clap::{CommandFactory as _, FromArgMatches as _, Parser, Subcommand};
use clap_complete::Shell;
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
    /// Print the command line's completions for a shell.
    Completions {
        /// The shell to complete in.
        shell: Shell,
    },
    /// Print the command line's man page, in roff.
    Man,
}

/// The order `--help` lists the commands in, which the modules they come
/// from do not decide.
const HELP_ORDER: [&str; 13] = [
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
    "completions",
    "man",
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
        Command::Completions { shell } => {
            let mut command = command_line();
            let name = command.get_name().to_owned();
            clap_complete::generate(shell, &mut command, name, &mut io::stdout());
            Ok(())
        }
        Command::Man => Ok(clap_mangen::Man::new(command_line()).render(&mut io::stdout())?),
    }
}
