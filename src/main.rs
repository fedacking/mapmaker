mod ascii;
mod checks;
mod cli;
mod layout;
mod svg;
mod view;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::Parser;
use mapmaker_format::Diagnostic;

use crate::cli::{Cli, Command};
use crate::layout::Dungeon;
use crate::view::{Audience, Focus, View};

fn main() -> ExitCode {
    let result = match Cli::parse().command {
        Command::Render {
            file,
            out,
            gm,
            px,
            battle_px,
        } => load(&file)
            .and_then(|dungeon| render(&dungeon, &file, out, audience(gm), px, battle_px)),
        Command::Check { file } => {
            load(&file).map(|dungeon| println!("{}", summary(&file, &dungeon)))
        }
        Command::Ascii {
            file,
            room,
            phase,
            gm,
        } => {
            let phase = phase.map(|phase| phase.get() - 1);
            load(&file).and_then(|dungeon| preview(&dungeon, room.as_deref(), phase, audience(gm)))
        }
        Command::Manual => {
            print!("{}", mapmaker_format::manual::render(&cli::reference()));
            Ok(())
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(Failure::Reported) => ExitCode::FAILURE,
        Err(Failure::Message(message)) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

enum Failure {
    /// The problems were already printed, with line numbers.
    Reported,
    Message(String),
}

fn audience(gm: bool) -> Audience {
    if gm { Audience::Gm } else { Audience::Players }
}

/// Reads, parses and lays out a file, printing its errors and warnings.
fn load(file: &Path) -> Result<Dungeon, Failure> {
    let source = std::fs::read_to_string(file)
        .map_err(|error| Failure::Message(format!("{}: {error}", file.display())))?;
    let dungeon = mapmaker_format::parse(&source)
        .and_then(layout::lay_out)
        .map_err(|errors| {
            print_diagnostics(file, "error", &errors);
            Failure::Reported
        })?;
    print_diagnostics(file, "warning", &dungeon.warnings);
    Ok(dungeon)
}

fn print_diagnostics(file: &Path, kind: &str, diagnostics: &[Diagnostic]) {
    for diagnostic in diagnostics {
        eprintln!(
            "{}:{}: {kind}: {}",
            file.display(),
            diagnostic.line,
            diagnostic.message
        );
    }
}

fn summary(file: &Path, dungeon: &Dungeon) -> String {
    let rooms = &dungeon.map.rooms;
    let battle_maps: usize = rooms
        .iter()
        .filter(|room| room.has_battle_map())
        .map(|room| room.phases.len().max(1))
        .sum();
    format!(
        "{}: {} rooms, {} corridors, {} doors, {} battle maps, {} warnings",
        file.display(),
        rooms.len(),
        dungeon.map.corridors.len(),
        dungeon.doors.iter().filter(|door| !door.implicit).count(),
        battle_maps,
        dungeon.warnings.len()
    )
}

fn render(
    dungeon: &Dungeon,
    file: &Path,
    out: Option<PathBuf>,
    audience: Audience,
    px: u32,
    battle_px: u32,
) -> Result<(), Failure> {
    let directory = out
        .or_else(|| file.parent().map(Path::to_path_buf))
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&directory)
        .map_err(|error| Failure::Message(format!("{}: {error}", directory.display())))?;
    let stem = file
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("map");
    let mut documents = vec![(format!("{stem}-overview.svg"), svg::overview(dungeon, px))];
    for (room_index, room) in dungeon
        .map
        .rooms
        .iter()
        .enumerate()
        .filter(|(_, room)| room.has_battle_map())
    {
        let base = format!("{stem}-{}", slug(&room.id));
        if room.phases.is_empty() {
            let focus = Focus {
                room: room_index,
                phase: None,
            };
            documents.push((
                format!("{base}.svg"),
                svg::battle_map(dungeon, focus, audience, battle_px),
            ));
        }
        for (phase_index, phase) in room.phases.iter().enumerate() {
            let focus = Focus {
                room: room_index,
                phase: Some(phase_index),
            };
            let name = format!("{base}-p{}-{}.svg", phase_index + 1, slug(&phase.name));
            documents.push((name, svg::battle_map(dungeon, focus, audience, battle_px)));
        }
    }
    for (name, document) in documents {
        let path = directory.join(name);
        ::svg::save(&path, &document)
            .map_err(|error| Failure::Message(format!("{}: {error}", path.display())))?;
        println!("{}", path.display());
    }
    Ok(())
}

fn preview(
    dungeon: &Dungeon,
    room: Option<&str>,
    phase: Option<usize>,
    audience: Audience,
) -> Result<(), Failure> {
    let view = match room {
        None => View::overview(dungeon),
        Some(id) => {
            let room = dungeon
                .room_index(id)
                .ok_or_else(|| Failure::Message(format!("no room `{id}`")))?;
            let phases = dungeon.map.rooms[room].phases.len();
            if phase.is_some_and(|phase| phase >= phases) {
                return Err(Failure::Message(format!("room {id} has {phases} phases")));
            }
            View::battle(dungeon, Focus { room, phase }, audience)
        }
    };
    print!("{}", ascii::render(&view));
    Ok(())
}

/// Lowercase letters and digits, with runs of anything else as one `-`.
fn slug(text: &str) -> String {
    let lowered = text.to_ascii_lowercase();
    let words: Vec<&str> = lowered
        .split(|char: char| !char.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    words.join("-")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::Surface;

    #[test]
    fn slugs() {
        assert_eq!(slug("The Sluice Opens!"), "the-sluice-opens");
        assert_eq!(slug("3a"), "3a");
    }

    #[test]
    fn manual_examples_lay_out_without_warnings() {
        for (from, code) in mapmaker_format::manual::examples() {
            let map = mapmaker_format::parse(&code)
                .unwrap_or_else(|errors| panic!("example for {from}: {errors:?}"));
            let dungeon = layout::lay_out(map)
                .unwrap_or_else(|errors| panic!("example for {from}: {errors:?}\n{code}"));
            assert!(
                dungeon.warnings.is_empty(),
                "example for {from}: {:?}\n{code}",
                dungeon.warnings
            );
        }
    }

    #[test]
    fn manual_md_is_up_to_date() {
        let on_disk =
            std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/MANUAL.md")).unwrap();
        assert!(
            on_disk == mapmaker_format::manual::render(&cli::reference()),
            "MANUAL.md is stale; run `cargo build`"
        );
    }

    #[test]
    fn example_dungeon_renders_cleanly() {
        let source = include_str!("../examples/drowned-chapel.dungeon");
        let dungeon = layout::lay_out(mapmaker_format::parse(source).unwrap()).unwrap();
        assert!(dungeon.warnings.is_empty(), "{:?}", dungeon.warnings);
        let overview = svg::overview(&dungeon, 28).to_string();
        assert!(overview.contains("The Drowned Chapel"));
        let nave = dungeon.room_index("3").unwrap();
        let focus = Focus {
            room: nave,
            phase: Some(0),
        };
        let players = svg::battle_map(&dungeon, focus, Audience::Players, 60).to_string();
        let gm = svg::battle_map(&dungeon, focus, Audience::Gm, 60).to_string();
        assert!(gm.contains("Pressure plate") && !players.contains("Pressure plate"));
    }

    #[test]
    fn a_void_has_a_dashed_edge_and_a_caption_for_the_gm() {
        let source = "room 1 \"Gym\" 0,0 6x6 battle\n  void all \"open to level 0\"\n";
        let dungeon = layout::lay_out(mapmaker_format::parse(source).unwrap()).unwrap();
        let focus = Focus {
            room: 0,
            phase: None,
        };
        let gm = svg::battle_map(&dungeon, focus, Audience::Gm, 60).to_string();
        let players = svg::battle_map(&dungeon, focus, Audience::Players, 60).to_string();
        assert!(gm.contains("open to level 0") && gm.contains("stroke-dasharray"));
        assert!(!players.contains("open to level 0") && players.contains("stroke-dasharray"));
    }

    #[test]
    fn a_choked_corridor_end_is_drawn_collapsed() {
        let source = "room 1 \"A\" 0,0 4x4 battle\ncorridor 1.east@1 -> 9,1\ncollapsed 7,1 3x1\n";
        let dungeon = layout::lay_out(mapmaker_format::parse(source).unwrap()).unwrap();
        assert!(dungeon.warnings.is_empty(), "{:?}", dungeon.warnings);
        let overview = svg::overview(&dungeon, 28).to_string();
        assert!(overview.contains("id=\"collapsed\""), "{overview}");
        assert!(overview.contains("fill=\"url(#collapsed)\""), "{overview}");
    }

    /// Where `text` first appears in `document`.
    fn offset(document: &str, text: &str) -> usize {
        document
            .find(text)
            .unwrap_or_else(|| panic!("no {text:?} in {document}"))
    }

    #[test]
    fn the_key_lists_closed_rooms_last_under_closed() {
        let source = "room 1 \"Office\" 0,0 3x2\n  collapsed all\nroom 2 \"Hall\" 3,0 4x2\n";
        let dungeon = layout::lay_out(mapmaker_format::parse(source).unwrap()).unwrap();
        let overview = svg::overview(&dungeon, 28).to_string();
        assert!(offset(&overview, "2. Hall") < offset(&overview, "Closed"));
        assert!(offset(&overview, "Closed") < offset(&overview, "1. Office"));
    }

    #[test]
    fn the_key_lists_no_battle_map_for_a_closed_room() {
        let source = "room 1 \"Hall\" 0,0 6x6\nroom 9 \"Counting House\" -10,10 8x8 battle\n  collapsed all\n";
        let dungeon = layout::lay_out(mapmaker_format::parse(source).unwrap()).unwrap();
        assert!(dungeon.rooms[1].closed);
        let overview = svg::overview(&dungeon, 28).to_string();
        assert!(!overview.contains("Battle map"), "{overview}");
    }

    #[test]
    fn townhouse_renders_cleanly() {
        let source = include_str!("../examples/townhouse.dungeon");
        let dungeon = layout::lay_out(mapmaker_format::parse(source).unwrap()).unwrap();
        assert!(dungeon.warnings.is_empty(), "{:?}", dungeon.warnings);
        let overview = svg::overview(&dungeon, 28).to_string();
        assert!(overview.contains("The Merchant's Townhouse"));
        // The street is drawn as ground.
        assert!(overview.contains(svg::surface_fill(Surface::Ground)));
        // So is the courtyard, an `outdoors` room.
        let courtyard = &dungeon.rooms[dungeon.room_index("6").unwrap()];
        let ground = View::overview(&dungeon).ground;
        assert!(courtyard.squares.is_subset(&ground));
        // The gallery's void has a dashed edge on both maps; only the GM sees its caption.
        let focus = Focus {
            room: dungeon.room_index("7").unwrap(),
            phase: None,
        };
        let gm = svg::battle_map(&dungeon, focus, Audience::Gm, 60).to_string();
        let players = svg::battle_map(&dungeon, focus, Audience::Players, 60).to_string();
        assert!(gm.contains("open to the undercroft") && gm.contains("stroke-dasharray"));
        assert!(
            !players.contains("open to the undercroft") && players.contains("stroke-dasharray")
        );
        // So does its collapsed corner, on both maps.
        assert!(gm.contains("url(#collapsed)") && players.contains("url(#collapsed)"));
        // The counting house is closed: no number on the map, listed last under "Closed".
        let numbered = View::overview(&dungeon).room_labels;
        assert!(numbered.iter().all(|label| label.id != "9"));
        assert!(offset(&overview, "8. Hoist") < offset(&overview, "Closed"));
        assert!(offset(&overview, "Closed") < offset(&overview, "9. Counting House"));
        // It is the only closed room; the collapsed gallery corner closes nothing.
        let closed: Vec<&str> = dungeon
            .rooms
            .iter()
            .zip(&dungeon.map.rooms)
            .filter(|(placed, _)| placed.closed)
            .map(|(_, room)| room.id.as_str())
            .collect();
        assert_eq!(closed, ["9"]);
    }
}
