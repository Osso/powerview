mod client;
mod rooms;
mod scenes;
mod shades;
mod status;
mod util;

use anyhow::{Context, Result};
use clap::{Args, Parser, Subcommand};

use client::HubClient;

/// CLI for the Hunter Douglas PowerView Gen 2 hub.
#[derive(Parser, Debug)]
#[command(name = "powerview", version, about)]
struct Cli {
    /// Hub address (host or host:port). Falls back to the POWERVIEW_HUB env var.
    #[arg(long, global = true)]
    hub: Option<String>,

    /// Emit raw JSON instead of formatted output.
    #[arg(long, global = true)]
    json: bool,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Manage shades.
    Shades {
        #[command(subcommand)]
        command: ShadesCommand,
    },
    /// Manage scenes.
    Scenes {
        #[command(subcommand)]
        command: ScenesCommand,
    },
    /// List rooms.
    Rooms {
        #[command(subcommand)]
        command: RoomsCommand,
    },
    /// Show hub firmware and metadata.
    Status,
}

#[derive(Subcommand, Debug)]
pub enum ShadesCommand {
    /// List all shades.
    List,
    /// Show a single shade.
    Get(IdArg),
    /// Move a shade to a target open percentage (0-100).
    Move {
        /// Shade id.
        id: u32,
        /// Target open percentage, 0 (closed) to 100 (fully open).
        #[arg(long, value_parser = clap::value_parser!(u8).range(0..=100))]
        percent: u8,
    },
    /// Open a shade fully.
    Open(IdArg),
    /// Close a shade fully.
    Close(IdArg),
    /// Refresh a shade's reported position from the hardware.
    Refresh(IdArg),
}

#[derive(Subcommand, Debug)]
pub enum ScenesCommand {
    /// List all scenes.
    List,
    /// Activate a scene.
    Activate(IdArg),
}

#[derive(Subcommand, Debug)]
pub enum RoomsCommand {
    /// List all rooms.
    List,
}

/// A bare positional resource id, shared by several subcommands.
#[derive(Args, Debug)]
pub struct IdArg {
    /// Resource id.
    pub id: u32,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let hub = resolve_hub(cli.hub)?;
    let client = HubClient::new(&hub)?;

    match cli.command {
        Command::Shades { command } => shades::run(&client, &command, cli.json),
        Command::Scenes { command } => scenes::run(&client, &command, cli.json),
        Command::Rooms { command } => rooms::run(&client, &command, cli.json),
        Command::Status => status::run(&client, cli.json),
    }
}

/// Resolve the hub address from the `--hub` flag or the `POWERVIEW_HUB` env var.
fn resolve_hub(flag: Option<String>) -> Result<String> {
    if let Some(hub) = flag {
        return Ok(hub);
    }
    std::env::var("POWERVIEW_HUB")
        .context("no hub address: pass --hub <addr> or set the POWERVIEW_HUB environment variable")
}
