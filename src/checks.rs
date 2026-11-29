//! Problems with a map's layout. Errors stop rendering; warnings are reported
//! but the maps are still drawn.

use std::collections::BTreeMap;

use mapmaker_format::Diagnostic;
use mapmaker_format::grid::{Point, Rect, Size};
use mapmaker_format::model::{Contents, Map, Wall};
use mapmaker_format::vocab::DoorKind;

use crate::layout::{Dungeon, Owner, object_squares};

pub fn duplicate_ids(map: &Map) -> Vec<Diagnostic> {
    map.rooms
        .iter()
        .enumerate()
        .filter_map(|(index, room)| {
            let first = map.rooms[..index]
                .iter()
                .find(|earlier| earlier.id == room.id)?;
            Some(Diagnostic::new(
                room.line,
                format!(
                    "room id `{}` is already used on line {}",
                    room.id, first.line
                ),
            ))
        })
        .collect()
}

/// A room has one number, so every `label` line after its first is an error.
pub fn repeated_labels(map: &Map) -> Vec<Diagnostic> {
    map.rooms
        .iter()
        .filter_map(|room| Some((room, room.labels.split_first()?)))
        .flat_map(|(room, (first, later))| {
            later.iter().map(move |label| {
                Diagnostic::new(
                    label.line,
                    format!(
                        "room {} already has a label on line {}",
                        room.id, first.line
                    ),
                )
            })
        })
        .collect()
}

pub fn diagonal_walls(map: &Map) -> Vec<Diagnostic> {
    std::iter::once(&map.contents)
        .chain(map.rooms.iter().flat_map(|room| room.all_contents()))
        .flat_map(|contents| &contents.walls)
        .filter(|wall| {
            wall.corners
                .windows(2)
                .any(|step| step[0].x != step[1].x && step[0].y != step[1].y)
        })
        .map(|wall: &Wall| {
            Diagnostic::new(
                wall.line,
                "each step of a wall must be horizontal or vertical",
            )
        })
        .collect()
}

pub fn warnings(dungeon: &Dungeon) -> Vec<Diagnostic> {
    let floor = dungeon.floor(|_| false);
    let mut warnings = overlapping_rooms(dungeon);
    warnings.extend(contents_outside_rooms(dungeon));
    warnings.extend(labels_off_the_floor(dungeon));
    warnings.extend(labels_on_objects(dungeon));
    warnings.extend(tokens_off_the_floor(dungeon, &floor));
    warnings.extend(doors_onto_rock(dungeon, &floor));
    warnings.extend(corridors_through_rooms(dungeon));
    warnings.sort_by_key(|warning| warning.line);
    warnings
}

fn overlapping_rooms(dungeon: &Dungeon) -> Vec<Diagnostic> {
    let rooms = &dungeon.rooms;
    (0..rooms.len())
        .flat_map(|later| (0..later).map(move |earlier| (earlier, later)))
        .filter_map(|(earlier, later)| {
            let shared = rooms[later].squares.intersection(&rooms[earlier].squares).next()?;
            let (earlier_room, later_room) = (&dungeon.map.rooms[earlier], &dungeon.map.rooms[later]);
            Some(Diagnostic::new(
                later_room.line,
                format!(
                    "room {} overlaps room {} (square {shared}); rooms that touch should share a grid line instead",
                    later_room.id, earlier_room.id
                ),
            ))
        })
        .collect()
}

fn contents_outside_rooms(dungeon: &Dungeon) -> Vec<Diagnostic> {
    dungeon
        .rooms
        .iter()
        .zip(&dungeon.map.rooms)
        .flat_map(|(placed, room)| {
            placed.all_contents().flat_map(|contents: &Contents| &contents.features).filter_map(move |feature| {
                let outside = feature.shape.squares().into_iter().find(|square| !placed.squares.contains(square))?;
                Some(Diagnostic::new(
                    feature.line,
                    format!(
                        "{} reaches outside room {} (square {outside}); positions in a room are relative to its top-left corner",
                        feature.kind.as_ref(),
                        room.id
                    ),
                ))
            })
        })
        .collect()
}

fn labels_off_the_floor(dungeon: &Dungeon) -> Vec<Diagnostic> {
    dungeon
        .rooms
        .iter()
        .zip(&dungeon.map.rooms)
        .filter(|(placed, _)| !placed.squares.contains(&placed.label))
        .filter_map(|(placed, room)| {
            let label = room.labels.first()?;
            Some(Diagnostic::new(
                label.line,
                format!(
                    "label is not on the floor of room {} (square {}); positions in a room are relative to its top-left corner",
                    room.id, placed.label
                ),
            ))
        })
        .collect()
}

/// A room's number is drawn as an opaque disc, so a `label` on an object or
/// its caption hides it on the GM overview.
fn labels_on_objects(dungeon: &Dungeon) -> Vec<Diagnostic> {
    dungeon
        .rooms
        .iter()
        .zip(&dungeon.map.rooms)
        .filter(|(placed, _)| object_squares(&placed.contents).contains(&placed.label))
        .filter_map(|(placed, room)| {
            let label = room.labels.first()?;
            Some(Diagnostic::new(
                label.line,
                format!(
                    "label covers an object or its caption in room {} (square {}); the number would hide it",
                    room.id, placed.label
                ),
            ))
        })
        .collect()
}

fn tokens_off_the_floor(dungeon: &Dungeon, floor: &BTreeMap<Point, Owner>) -> Vec<Diagnostic> {
    dungeon
        .rooms
        .iter()
        .flat_map(|room| room.all_contents())
        .flat_map(|contents| &contents.tokens)
        .filter(|token| {
            Rect::new(
                token.at,
                Size {
                    width: token.size,
                    height: token.size,
                },
            )
            .squares()
            .any(|square| !floor.contains_key(&square))
        })
        .map(|token| {
            Diagnostic::new(
                token.line,
                format!("token {} is not entirely on floor", token.id),
            )
        })
        .collect()
}

fn doors_onto_rock(dungeon: &Dungeon, floor: &BTreeMap<Point, Owner>) -> Vec<Diagnostic> {
    dungeon
        .doors
        .iter()
        .filter(|door| !door.implicit && door.kind != DoorKind::Secret)
        .filter(|door| {
            door.edges()
                .flat_map(|edge| edge.sides())
                .any(|square| !floor.contains_key(&square))
        })
        .map(|door| {
            Diagnostic::new(
                door.line,
                "door opens onto solid rock; add a corridor or a room on the other side",
            )
        })
        .collect()
}

fn corridors_through_rooms(dungeon: &Dungeon) -> Vec<Diagnostic> {
    dungeon
        .corridors
        .iter()
        .flat_map(|corridor| {
            dungeon.rooms.iter().enumerate().filter(|(index, _)| !corridor.joins.contains(index)).filter_map(move |(index, room)| {
                let shared = corridor.squares.intersection(&room.squares).next()?;
                Some(Diagnostic::new(
                    corridor.line,
                    format!(
                        "corridor runs through room {} (square {shared}); add `->` waypoints to route around it",
                        dungeon.map.rooms[index].id
                    ),
                ))
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use crate::layout::lay_out;
    use mapmaker_format::parse;

    fn warnings(source: &str) -> Vec<String> {
        lay_out(parse(source).unwrap())
            .unwrap()
            .warnings
            .into_iter()
            .map(|warning| warning.message)
            .collect()
    }

    #[test]
    fn warns_about_overlaps_rock_and_strays() {
        let found =
            warnings("room 1 \"A\" 0,0 4x4\n  chest 9,9\nroom 2 \"B\" 3,0 4x4\ndoor 1.north@1\n");
        assert!(
            found.iter().any(|warning| warning.contains("overlaps")),
            "{found:?}"
        );
        assert!(
            found.iter().any(|warning| warning.contains("solid rock")),
            "{found:?}"
        );
        assert!(
            found
                .iter()
                .any(|warning| warning.contains("outside room 1")),
            "{found:?}"
        );
    }

    #[test]
    fn warns_about_a_label_off_the_floor() {
        let found = warnings(
            "room 1 \"Hall\" 2,2 4x4\n  label 9,1\nroom 2 \"Offices\" poly 10,0 24,0 24,6 16,6 16,14 10,14\n  label 10,10\n",
        );
        assert_eq!(
            found,
            [
                "label is not on the floor of room 1 (square 11,3); positions in a room are relative to its top-left corner",
                "label is not on the floor of room 2 (square 20,10); positions in a room are relative to its top-left corner",
            ]
        );
    }

    #[test]
    fn a_label_on_the_floor_is_fine() {
        let found = warnings("room 1 \"Hall\" 2,2 4x4\n  label 1,1\n");
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn a_second_label_in_a_room_is_reported() {
        let source = "room 1 \"Hall\" 0,0 4x4\n  label 1,1\n  label 2,2\n";
        let diagnostics = match parse(source).and_then(lay_out) {
            Ok(dungeon) => dungeon.warnings,
            Err(errors) => errors,
        };
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.message.contains("label")),
            "{diagnostics:?}"
        );
    }

    #[test]
    fn warns_about_a_label_on_an_object() {
        let found = warnings("room 1 \"Hall\" 0,0 6x6\n  chest 2,2\n  label 2,2\n");
        assert!(
            found.iter().any(|warning| warning.contains("label")),
            "{found:?}"
        );
    }

    #[test]
    fn warns_when_a_corridor_cuts_through_a_room() {
        let found = warnings(
            "room 1 \"A\" 0,0 2x2\nroom 2 \"B\" 10,0 2x2\nroom 3 \"C\" 5,0 2x2\ncorridor 1.east@0 -> 2.west@0\n",
        );
        assert!(
            found
                .iter()
                .any(|warning| warning.contains("through room 3")),
            "{found:?}"
        );
    }

    #[test]
    fn diagonal_walls_and_duplicate_ids_are_errors() {
        let errors = lay_out(
            parse("room 1 \"A\" 0,0 4x4\n  wall 0,0 -> 2,2\nroom 1 \"B\" 9,9 1x1\n").unwrap(),
        )
        .unwrap_err();
        assert_eq!(errors.len(), 2);
    }
}
