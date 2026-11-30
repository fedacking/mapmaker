//! A text preview of a view: one character per square, with coordinate
//! rulers and a legend of the characters used. Meant for checking a layout in
//! a terminal, or by a language model, without opening an image.

use std::collections::{BTreeMap, BTreeSet};

use mapmaker_format::grid::{Point, Rect};
use mapmaker_format::model::Feature;
use mapmaker_format::vocab::{DoorKind, FeatureKind, FeatureLayer};

use crate::layout::{Owner, Surface};
use crate::view::{RoomLabel, View, VisibleDoor, token_rect};

/// What a square shows, and the legend entry for it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Mark {
    glyph: char,
    meaning: String,
}

impl Mark {
    fn new(glyph: char, meaning: impl Into<String>) -> Self {
        Mark {
            glyph,
            meaning: meaning.into(),
        }
    }
}

pub fn render(view: &View) -> String {
    let marks = marks(view);
    let rows = (view.area.top()..view.area.bottom()).map(|y| {
        let line: String = (view.area.left()..view.area.right())
            .map(|x| marks.get(&Point::new(x, y)).map_or(' ', |mark| mark.glyph))
            .collect();
        format!("{y:>4} {}", line.trim_end())
    });
    let legend: BTreeSet<&Mark> = marks
        .values()
        .filter(|mark| !mark.meaning.is_empty())
        .collect();
    let legend: Vec<String> = legend
        .into_iter()
        .map(|mark| format!("{} {}", mark.glyph, mark.meaning))
        .collect();
    let tokens: Vec<String> = view
        .tokens
        .iter()
        .map(|token| format!("{} at {}", token.id, token.at))
        .collect();
    let mut out: Vec<String> = rulers(view.area);
    out.extend(rows);
    out.push(format!("legend: {}", legend.join(", ")));
    if !tokens.is_empty() {
        out.push(format!("tokens: {}", tokens.join(", ")));
    }
    out.join("\n") + "\n"
}

/// Every marked square inside the view's area; both the grid and the legend
/// come from these. Later layers cover earlier ones: rock, floor, terrain,
/// objects, doors, room numbers, tokens. Rock is marked only around rooms
/// and corridors: `outside` ground has no wall.
fn marks(view: &View) -> BTreeMap<Point, Mark> {
    let rock = view
        .floor
        .iter()
        .filter(|(_, owner)| **owner != Owner::Outside)
        .flat_map(|(square, _)| surrounding(*square))
        .filter(|square| !view.floor.contains_key(square))
        .map(|square| (square, Mark::new('#', "wall")));
    let floor_marks = view
        .floor
        .keys()
        .map(|square| (*square, surface_mark(view.surface(*square))));
    let terrain =
        layer(view, FeatureLayer::Terrain).filter(|(square, _)| view.floor.contains_key(square));
    let objects = layer(view, FeatureLayer::Object);
    let doors = view.doors.iter().flat_map(door_marks);
    let labels = view.room_labels.iter().flat_map(label_marks);
    let tokens = view
        .tokens
        .iter()
        .flat_map(|token| token_rect(token).squares())
        .map(|square| (square, Mark::new('@', "token")));
    rock.chain(floor_marks)
        .chain(terrain)
        .chain(objects)
        .chain(doors)
        .chain(labels)
        .chain(tokens)
        .filter(|(square, _)| view.area.contains(*square))
        .collect()
}

fn layer(view: &View, layer: FeatureLayer) -> impl Iterator<Item = (Point, Mark)> + '_ {
    view.features
        .iter()
        .filter(move |feature| feature.kind.layer() == layer)
        .flat_map(|feature| {
            let mark = feature_mark(feature);
            feature
                .shape
                .squares()
                .into_iter()
                .map(move |square| (square, mark.clone()))
        })
}

/// A door's glyph on the square outside each of its edges. Archways have none.
fn door_marks(door: &VisibleDoor) -> impl Iterator<Item = (Point, Mark)> + '_ {
    let kind = door.placed.kind;
    door_glyph(kind)
        .map(|glyph| Mark::new(glyph, kind.as_ref()))
        .into_iter()
        .flat_map(|mark| {
            door.outer_squares
                .iter()
                .map(move |square| (*square, mark.clone()))
        })
}

/// A room's id, written from its label square, with no legend entry.
fn label_marks(label: &RoomLabel) -> impl Iterator<Item = (Point, Mark)> + '_ {
    label
        .id
        .chars()
        .zip(0..)
        .map(|(glyph, offset)| (label.square + Point::new(offset, 0), Mark::new(glyph, "")))
}

fn surface_mark(surface: Surface) -> Mark {
    match surface {
        Surface::Floor => Mark::new('.', "floor"),
        Surface::Ground => Mark::new('\'', "ground"),
    }
}

fn feature_mark(feature: &Feature) -> Mark {
    match feature.kind {
        FeatureKind::Stairs if feature.stairs.down => Mark::new('>', "stairs down"),
        FeatureKind::Stairs => Mark::new('<', "stairs up"),
        kind => Mark::new(feature_glyph(kind), kind.as_ref()),
    }
}

fn feature_glyph(kind: FeatureKind) -> char {
    match kind {
        FeatureKind::Water => '~',
        FeatureKind::Deep => '=',
        FeatureKind::Rubble => ':',
        FeatureKind::Pit => '_',
        FeatureKind::Void => 'v',
        FeatureKind::Collapsed => '%',
        FeatureKind::Lava => '!',
        FeatureKind::Mud => ',',
        FeatureKind::Ice => '-',
        FeatureKind::Pillar => 'O',
        FeatureKind::Statue => '&',
        FeatureKind::Altar => 'A',
        FeatureKind::Chest => '$',
        FeatureKind::Trap => '^',
        FeatureKind::Stairs => '<',
        FeatureKind::Brazier => '*',
        FeatureKind::Well | FeatureKind::Fountain => 'o',
        FeatureKind::Throne => 'T',
        FeatureKind::Table => 't',
        FeatureKind::Bed => 'b',
        FeatureKind::Crate => 'x',
        FeatureKind::Barrel => 'u',
        FeatureKind::Text => '"',
    }
}

/// `None` for an archway, which is just a gap.
fn door_glyph(kind: DoorKind) -> Option<char> {
    match kind {
        DoorKind::Door => Some('+'),
        DoorKind::Double => Some('D'),
        DoorKind::Locked => Some('L'),
        DoorKind::Secret => Some('S'),
        DoorKind::Portcullis => Some('H'),
        DoorKind::Arch => None,
    }
}

/// The eight squares around a square.
fn surrounding(square: Point) -> impl Iterator<Item = Point> {
    (-1..=1)
        .flat_map(move |dy| (-1..=1).map(move |dx| square + Point::new(dx, dy)))
        .filter(move |other| *other != square)
}

/// Two lines of x coordinates: tens (on multiples of ten) and units.
fn rulers(area: Rect) -> Vec<String> {
    let columns = area.left()..area.right();
    let tens: String = columns
        .clone()
        .map(|x| if x % 10 == 0 { digit(x / 10) } else { ' ' })
        .collect();
    let units: String = columns.map(digit).collect();
    vec![format!("     {}", tens.trim_end()), format!("     {units}")]
}

fn digit(value: i32) -> char {
    char::from_digit(value.rem_euclid(10) as u32, 10).unwrap_or('?')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::lay_out;
    use crate::view::{Audience, Focus};
    use mapmaker_format::parse;
    use mapmaker_format::vocab::CellChar;
    use strum::IntoEnumIterator;

    #[test]
    fn draws_rooms_doors_and_a_legend() {
        let source = "room 1 \"A\" 0,0 3x3\n  pillar 1,1\nroom 2 \"B\" 6,0 3x3\ncorridor 1.east@1 -> 2.west@1\ndoor 2.west@1 locked\n";
        let dungeon = lay_out(parse(source).unwrap()).unwrap();
        let text = render(&View::overview(&dungeon));
        assert!(
            text.contains("   0 #.1.###...#\n   1 #.O...L.2.#\n"),
            "{text}"
        );
        assert!(
            text.contains("legend: # wall, . floor, L locked, O pillar"),
            "{text}"
        );
    }

    #[test]
    fn outside_ground_has_no_wall_around_it() {
        let source = "room 1 \"A\" 1,0 3x2\n  door south@1\noutside 0,2 5x2\n";
        let dungeon = lay_out(parse(source).unwrap()).unwrap();
        let text = render(&View::overview(&dungeon));
        let rows = "  -1  #####\n   0  #.1.#\n   1  #...#\n   2  ''+''\n   3  '''''\n   4 \n";
        assert!(text.contains(rows), "{text}");
        assert!(
            text.ends_with("legend: # wall, ' ground, + door, . floor\n"),
            "{text}"
        );
    }

    #[test]
    fn a_void_is_marked_v() {
        let source = "room 1 \"A\" 0,0 4x2\n  void 0,1 4x1\n";
        let dungeon = lay_out(parse(source).unwrap()).unwrap();
        let text = render(&View::overview(&dungeon));
        let rows = "   0 #.1..#\n   1 #vvvv#\n";
        assert!(text.contains(rows), "{text}");
        assert!(
            text.ends_with("legend: # wall, . floor, v void\n"),
            "{text}"
        );
    }

    #[test]
    fn a_closed_room_is_marked_collapsed_with_no_number() {
        let source = "room 1 \"Hall\" 0,0 4x2\nroom 2 \"Office\" 4,0 3x2\n  collapsed all\n";
        let dungeon = lay_out(parse(source).unwrap()).unwrap();
        let text = render(&View::overview(&dungeon));
        let rows = "   0 #.1..%%%#\n   1 #....%%%#\n";
        assert!(text.contains(rows), "{text}");
        assert!(
            text.ends_with("legend: # wall, % collapsed, . floor\n"),
            "{text}"
        );
    }

    /// A terrain character in a `cells` row shows as the same character in
    /// the preview.
    #[test]
    fn cell_characters_and_preview_glyphs_agree() {
        for cell in CellChar::iter() {
            if let Some(kind) = cell.feature() {
                assert_eq!(feature_glyph(kind).to_string(), cell.as_ref(), "{kind:?}");
            }
        }
    }

    #[test]
    fn legend_lists_only_marks_in_the_grid() {
        // Room 2's locked door marks the corridor square just right of room 1's area.
        let source = "room 1 \"A\" 0,0 3x3 battle margin=1\nroom 2 \"B\" 3,0 1x3\nroom 3 \"C\" 8,0 3x3\ncorridor 2.east@1 -> 3.west@1\ndoor 2.east@1 locked\n";
        let dungeon = lay_out(parse(source).unwrap()).unwrap();
        let focus = Focus {
            room: 0,
            phase: None,
        };
        let text = render(&View::battle(&dungeon, focus, Audience::Gm));
        assert!(text.ends_with("legend: # wall, . floor\n"), "{text}");
    }
}
