//! MANUAL.md, generated from the vocabulary in `vocab.rs`: every keyword,
//! flag and character comes from an enum, and its description from that
//! variant's doc comment. Only the general explanations are written here.

use std::fmt::Write;

use strum::{EnumMessage, IntoEnumIterator};

use crate::vocab::*;

const FEATURE_SYNTAX: &str = r#"KIND SHAPE ["LABEL"] [FLAGS]"#;

const FEATURE_EXAMPLE: &str = "\
room 1 \"Shrine\" 0,0 10x8
  water 0,5 10x3
  pillar 2,2
  statue 4,1 2x2 \"Dagon idol\"
  trap 5,4 \"Pressure plate\"
  stairs 8,0 2x3 down south
  chest 1,1 hidden";

const INTRO: &str = "\
A `.dungeon` file describes a dungeon one line at a time. Each line starts with a keyword (`room`, `door`, `pillar`, ...). Indenting a line with spaces puts it inside the `room` or `phase` above it. `#` starts a comment, except inside quotes and `|` rows. Quoted text may use `\\\"` for a quote, `\\\\` for a backslash and `\\n` for a line break.

After the keyword come its required words, then an optional \"TEXT\", then flags and `NAME=N` settings in any order.

**Coordinates.** One unit is one square. `X,Y` names a square, or the grid corner at its top-left. X grows to the right and Y grows downward; negative numbers are fine. Rooms use map coordinates. Everything inside a room uses coordinates relative to the room's top-left corner.";

/// The full manual. `command_line` is the CLI reference as Markdown, rendered
/// by the caller (this crate doesn't know the CLI).
pub fn render(command_line: &str) -> String {
    let mut out = String::new();
    out.push_str("<!--\n  GENERATED FILE: do not edit by hand.\n  build.rs writes it on every `cargo build`, from the doc comments in\n  crates/format/src/vocab.rs (keywords and options), the text in\n  crates/format/src/manual.rs, and the CLI definition in src/cli.rs.\n-->\n\n");
    out.push_str("# mapmaker manual\n\n");
    out.push_str(INTRO);
    out.push_str("\n\n## Contents\n\n");
    for keyword in Keyword::iter() {
        let _ = writeln!(out, "- [`{0}`](#{0})", keyword.as_ref());
    }
    out.push_str("- [Features](#features)\n- [Shapes](#shapes)\n- [Wall spots](#wall-spots)\n- [Door kinds](#door-kinds)\n- [Token flags](#token-flags)\n- [Room flags and settings](#room-flags-and-settings)\n- [Command line](#command-line)\n\n");

    out.push_str("## Statements\n\n");
    for keyword in Keyword::iter() {
        statement(&mut out, keyword);
    }

    out.push_str("## Features\n\n");
    let _ = writeln!(out, "```text\n{FEATURE_SYNTAX}\n```\n");
    let _ = writeln!(
        out,
        "Puts terrain or an object on the map. *Allowed:* {}. The line starts with the kind itself. SHAPE is any of the *Shapes* except `cells`, and `all` only for terrain in a room or phase; objects fill the shape's bounding box. LABEL is a caption, shown on GM maps only (except for `text`).\n",
        places(FEATURE_PLACES)
    );
    out.push_str("| Kind | Layer | Meaning |\n|---|---|---|\n");
    for kind in FeatureKind::iter() {
        let _ = writeln!(
            out,
            "| `{}` | {} | {} |",
            kind.as_ref(),
            kind.layer().as_ref(),
            one_line(doc(&kind))
        );
    }
    out.push_str("\nFlags:\n\n");
    table::<FeatureFlag>(&mut out, "Flag");
    let _ = writeln!(out, "```dungeon\n{FEATURE_EXAMPLE}\n```\n");

    out.push_str("## Shapes\n\n| Shape | Meaning |\n|---|---|\n");
    out.push_str("| `X,Y` | The single square X,Y. |\n| `X,Y WxH` | A rectangle W squares wide and H tall, with its top-left square at X,Y. |\n");
    for shape in ShapeKeyword::iter() {
        let _ = writeln!(out, "| `{}` | {} |", shape.as_ref(), one_line(doc(&shape)));
    }
    out.push_str("\nCharacters in `cells` rows (each row starts with `|`):\n\n");
    table::<CellChar>(&mut out, "Character");

    out.push_str("## Wall spots\n\n");
    out.push_str("A wall spot names a place on a room's wall: `ROOM.SIDE@OFFSET`. For example, `2.east@3` is room 2's east wall, 3 squares from its top. Offsets are measured on the room's bounding box; on round and irregular rooms the passage reaches inward until it meets floor.\n\n");
    table::<Side>(&mut out, "Side");

    out.push_str("## Door kinds\n\n");
    table::<DoorKind>(&mut out, "Kind");
    out.push_str("Directions for `door X,Y v|h`:\n\n");
    table::<Orientation>(&mut out, "Word");

    out.push_str("## Token flags\n\n");
    table::<TokenFlag>(&mut out, "Flag");

    out.push_str("## Room flags and settings\n\n");
    table::<RoomFlag>(&mut out, "Flag");
    table::<Setting>(&mut out, "Setting");

    out.push_str("## Command line\n\n");
    out.push_str(command_line.trim_end());
    out.push('\n');
    out
}

/// Every `dungeon` example in the manual, with where it comes from. Each must
/// parse and lay out without warnings.
pub fn examples() -> Vec<(String, String)> {
    let keyword_examples = Keyword::iter().flat_map(|keyword| {
        code_blocks(doc(&keyword))
            .into_iter()
            .map(move |code| (format!("`{}`", keyword.as_ref()), code))
    });
    keyword_examples
        .chain([("features".to_string(), FEATURE_EXAMPLE.to_string())])
        .collect()
}

fn statement(out: &mut String, keyword: Keyword) {
    let _ = writeln!(out, "### {}\n", keyword.as_ref());
    let _ = writeln!(
        out,
        "```text\n{}\n```\n",
        keyword.get_message().unwrap_or(keyword.as_ref())
    );
    let _ = writeln!(out, "*Allowed:* {}.\n", places(keyword.places()));
    let _ = writeln!(out, "{}\n", doc(&keyword));
}

fn places(places: &[Place]) -> String {
    places
        .iter()
        .map(|place| {
            one_line(doc(place))
                .to_lowercase()
                .trim_end_matches('.')
                .to_string()
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// A two-column table of an enum's words and their doc comments.
fn table<T: IntoEnumIterator + EnumMessage + AsRef<str>>(out: &mut String, heading: &str) {
    let _ = writeln!(out, "| {heading} | Meaning |\n|---|---|");
    for item in T::iter() {
        let _ = writeln!(out, "| `{}` | {} |", item.as_ref(), one_line(doc(&item)));
    }
    out.push('\n');
}

fn doc<T: EnumMessage>(item: &T) -> &'static str {
    item.get_documentation().unwrap_or_default().trim_end()
}

fn one_line(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace('|', "\\|")
}

/// The contents of ```dungeon fenced blocks.
fn code_blocks(markdown: &str) -> Vec<String> {
    markdown
        .split("```dungeon\n")
        .skip(1)
        .filter_map(|after_fence| {
            after_fence
                .split_once("```")
                .map(|(code, _)| code.trim_end().to_string())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;

    #[test]
    fn every_keyword_has_an_example() {
        let examples = examples();
        for keyword in Keyword::iter() {
            let label = format!("`{}`", keyword.as_ref());
            let uses_it = examples
                .iter()
                .filter(|(from, _)| *from == label)
                .any(|(_, code)| {
                    code.lines()
                        .any(|line| line.split_whitespace().next() == Some(keyword.as_ref()))
                });
            assert!(
                uses_it,
                "the docs for {label} need a dungeon example using it"
            );
        }
    }

    #[test]
    fn examples_parse() {
        for (from, code) in examples() {
            parse(&code).unwrap_or_else(|errors| panic!("example for {from}: {errors:?}\n{code}"));
        }
    }

    /// One valid line per keyword, to try in every place.
    fn sample(keyword: Keyword) -> &'static str {
        match keyword {
            Keyword::Map => "map \"T\"",
            Keyword::Scale => "scale \"5 ft\"",
            Keyword::Note => "note \"N\"",
            Keyword::Room => "room 9 \"R\" 50,50 2x2",
            Keyword::Label => "label 0,0",
            Keyword::Phase => "phase \"P\"",
            Keyword::Corridor => "corridor 0,0 -> 0,3",
            Keyword::Outside => "outside 0,0 2x2",
            Keyword::Door => "door 1,0 v",
            Keyword::Wall => "wall 0,0 -> 1,0",
            Keyword::Token => "token T 0,0",
        }
    }

    #[test]
    fn keywords_are_accepted_exactly_where_documented() {
        for keyword in Keyword::iter() {
            for place in Place::iter() {
                let line = sample(keyword);
                let source = match place {
                    Place::Top => line.to_string(),
                    Place::Room => format!("room 1 \"A\" 0,0 4x4\n  {line}"),
                    Place::Phase => format!("room 1 \"A\" 0,0 4x4\n  phase \"P\"\n    {line}"),
                };
                let documented = keyword.places().contains(&place);
                assert_eq!(
                    parse(&source).is_ok(),
                    documented,
                    "`{}` in {}",
                    keyword.as_ref(),
                    place.as_ref()
                );
            }
        }
    }
}
