//! A text preview of a view: one character per square, with coordinate
//! rulers and a legend of the characters used. Meant for checking a layout in
//! a terminal, or by a language model, without opening an image.

use std::collections::{BTreeMap, BTreeSet};

use mapmaker_format::grid::{Point, Rect};
use mapmaker_format::model::Feature;
use mapmaker_format::vocab::{DoorKind, FeatureKind, FeatureLayer};

use crate::view::{View, token_rect};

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
        .tokens()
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

/// Every marked square. Later layers cover earlier ones: rock, floor,
/// terrain, objects, doors, room numbers, tokens.
fn marks(view: &View) -> BTreeMap<Point, Mark> {
    let rock = view
        .floor
        .keys()
        .flat_map(|square| surrounding(*square))
        .filter(|square| !view.floor.contains_key(square))
        .map(|square| (square, Mark::new('#', "wall")));
    let floor_marks = view
        .floor
        .keys()
        .map(|square| (*square, Mark::new('.', "floor")));
    let terrain =
        layer(view, FeatureLayer::Terrain).filter(|(square, _)| view.floor.contains_key(square));
    let objects = layer(view, FeatureLayer::Object);
    let doors = view.doors().flat_map(|door| {
        let mark = door_glyph(door.kind).map(|glyph| Mark::new(glyph, door.kind.as_ref()));
        // Mark the square on the far side from the door's room (for most doors, the corridor).
        let squares = door.edges().map(|edge| {
            let [before, after] = edge.sides();
            match door.room {
                Some(room) if view.dungeon.rooms[room].squares.contains(&before) => after,
                _ => before,
            }
        });
        squares
            .zip(std::iter::repeat_n(mark, door.width as usize))
            .filter_map(|(square, mark)| Some((square, mark?)))
    });
    let labels = view
        .focus
        .is_none()
        .then(|| room_labels(view))
        .into_iter()
        .flatten();
    let tokens = view
        .tokens()
        .flat_map(|token| token_rect(token).squares())
        .map(|square| (square, Mark::new('@', "token")));
    rock.chain(floor_marks)
        .chain(terrain)
        .chain(objects)
        .chain(doors)
        .chain(labels)
        .chain(tokens)
        .collect()
}

fn layer<'v>(view: &'v View, layer: FeatureLayer) -> impl Iterator<Item = (Point, Mark)> + 'v {
    view.features()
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

/// Each room's id, written from its label square, with no legend entry.
fn room_labels(view: &View) -> Vec<(Point, Mark)> {
    view.dungeon
        .rooms
        .iter()
        .zip(&view.dungeon.map.rooms)
        .flat_map(|(placed, room)| {
            room.id.chars().zip(0..).map(move |(glyph, offset)| {
                (placed.label + Point::new(offset, 0), Mark::new(glyph, ""))
            })
        })
        .collect()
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
    use mapmaker_format::parse;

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
}
