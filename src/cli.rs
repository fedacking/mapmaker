//! The command-line interface. build.rs also includes this file, to put the
//! commands' help into MANUAL.md, so it may only depend on clap.

use std::num::NonZeroUsize;
use std::path::PathBuf;

use clap::{CommandFactory, Parser, Subcommand};

/// Dungeon maps from a text description.
#[derive(Parser)]
#[command(name = "mapmaker", version)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Write the GM overview and the battle maps as SVG files.
    ///
    /// Writes NAME-overview.svg (the numbered map with its room key) and, for
    /// each room with a battle map, NAME-ROOM.svg or one NAME-ROOM-pN-PHASE.svg
    /// per phase. Battle maps are for players: traps, hidden features and
    /// tokens, secret doors, labels other than `text`, and corridors behind
    /// secret doors are left off unless --gm is given.
    Render {
        /// The .dungeon file.
        file: PathBuf,
        /// Directory for the SVG files; defaults to the input file's directory.
        #[arg(short, long)]
        out: Option<PathBuf>,
        /// Draw battle maps for the GM, showing everything.
        #[arg(long)]
        gm: bool,
        /// Pixels per square on the overview.
        #[arg(long, default_value_t = 28)]
        px: u32,
        /// Pixels per square on battle maps.
        #[arg(long, default_value_t = 60)]
        battle_px: u32,
    },
    /// Report errors and layout warnings without writing anything.
    Check {
        /// The .dungeon file.
        file: PathBuf,
    },
    /// Print a text preview, one character per square, with coordinate rulers.
    Ascii {
        /// The .dungeon file.
        file: PathBuf,
        /// Preview this room's battle map instead of the whole dungeon.
        #[arg(long)]
        room: Option<String>,
        /// With --room: preview this phase, counting from 1.
        #[arg(long, requires = "room")]
        phase: Option<NonZeroUsize>,
        /// With --room: show what players can't see.
        #[arg(long, requires = "room")]
        gm: bool,
    },
    /// Print the reference manual (the same text as MANUAL.md).
    Manual,
}

/// Markdown with the help text of the program and of each command, for the manual.
pub fn reference() -> String {
    let mut command = Cli::command();
    command.build();
    let mut text = format!("```text\n{}```\n", command.render_long_help());
    for subcommand in command
        .get_subcommands_mut()
        .filter(|subcommand| subcommand.get_name() != "help")
    {
        let name = subcommand.get_name().to_string();
        text.push_str(&format!(
            "\n### mapmaker {name}\n\n```text\n{}```\n",
            subcommand.render_long_help()
        ));
    }
    text
}
