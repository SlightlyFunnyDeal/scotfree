//! Retirement planning application in a window.
#![windows_subsystem = "windows"]

use clap::Parser;
use scotfree::DesktopArgs;

/// Open the interactive planner for a plan or scenario in a window.
#[derive(Parser)]
#[command(
    name = env!("CARGO_BIN_NAME"),
    version,
    about = "Retirement planning application in a window."
)]
struct Cli {
    #[command(flatten)]
    args: DesktopArgs,
}

fn main() -> anyhow::Result<()> {
    scotfree::run_desktop(&Cli::parse().args)
}
