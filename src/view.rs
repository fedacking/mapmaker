//! What one map shows: the area it covers, the visible floor and walls, the
//! features, tokens and doors that are drawn, room numbers and the phase's
//! notes. A `View` owns all of it, already chosen for its audience, so both
//! renderers (SVG and ASCII) draw a `View` without looking at the dungeon.
//!
//! Walls run wherever the owner of the floor changes, and where floor meets
//! rock, except at the edge of `outside` ground: open ground just ends.
//!
//! The overview shows everything a GM needs and no tokens. A battle map shows
//! one room (plus a margin), its tokens, and optionally one phase's contents.
//! Player battle maps leave out hidden things: traps, `hidden` features and
//! tokens, secret doors, labels other than `text`, and corridors that leave
//! the room through a secret door.

use std::collections::{BTreeMap, BTreeSet};

use mapmaker_format::grid::{Point, Rect, Size};
use mapmaker_format::model::{Contents, Feature, Phase, Token, Wall};
use mapmaker_format::vocab::{DoorKind, FeatureKind, Orientation};

use crate::layout::{Dungeon, Edge, Owner, PlacedDoor, PlacedRoom, Surface};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Audience {
    Gm,
    Players,
}

impl Audience {
    /// Whether this audience sees hidden things: traps and `hidden` features
    /// and tokens, secret doors, labels on features other than `text`,
    /// corridors that leave a battle map's room through a secret door, and
    /// phase notes.
    fn shows_hidden(self) -> bool {
        self == Audience::Gm
    }
}

/// The room a battle map is of, and the phase if any.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Focus {
    pub room: usize,
    pub phase: Option<usize>,
}

/// Everything one map draws, already chosen for its audience. Features and
/// doors may lie partly or wholly outside `area`: a caption can reach into the
/// map from a feature outside it, so each renderer clips to the area itself.
pub struct View {
    pub area: Rect,
    pub floor: BTreeMap<Point, Owner>,
    /// Open squares drawn as outdoor ground rather than floor.
    pub ground: BTreeSet<Point>,
    pub walls: BTreeSet<Edge>,
    /// In drawing order.
    pub features: Vec<Feature>,
    /// In drawing order.
    pub tokens: Vec<Token>,
    pub doors: Vec<VisibleDoor>,
    /// Room numbers, drawn only on the overview.
    pub room_labels: Vec<RoomLabel>,
    /// The focused phase's notes, shown only on GM battle maps.
    pub phase_notes: Vec<String>,
}

/// A door the map draws.
pub struct VisibleDoor {
    pub placed: PlacedDoor,
    /// For each of the door's edges, the side away from the door's room.
    pub outer_squares: Vec<Point>,
}

/// Where a room's number goes.
pub struct RoomLabel {
    pub square: Point,
    pub id: String,
}

impl View {
    pub fn overview(dungeon: &Dungeon) -> Self {
        let floor = dungeon.floor(|_| false);
        let area = Rect::around(floor.keys().copied()).map_or(
            Rect::new(
                Point::default(),
                Size {
                    width: 1,
                    height: 1,
                },
            ),
            |bounds| bounds.grow(1),
        );
        View {
            room_labels: room_labels(dungeon),
            ..View::new(dungeon, area, Audience::Gm, floor, None, &[])
        }
    }

    pub fn battle(dungeon: &Dungeon, focus: Focus, audience: Audience) -> Self {
        let room = &dungeon.rooms[focus.room];
        let phase = focus.phase.map(|phase| &room.phases[phase]);
        let cast = cast(room, phase);
        let token_area = cast
            .iter()
            .flat_map(|contents| &contents.tokens)
            .map(token_rect);
        let area = token_area.fold(
            room.bounds.grow(dungeon.map.rooms[focus.room].margin),
            |area, token| area.union(&token),
        );
        let floor = dungeon.floor(|corridor| {
            !audience.shows_hidden() && corridor.secret_from.contains(&focus.room)
        });
        View::new(dungeon, area, audience, floor, phase, &cast)
    }

    /// A view without room labels. `phase` adds its features, walls and
    /// notes; `cast` is where tokens come from.
    fn new(
        dungeon: &Dungeon,
        area: Rect,
        audience: Audience,
        floor: BTreeMap<Point, Owner>,
        phase: Option<&Phase>,
        cast: &[&Contents],
    ) -> Self {
        let scenery = scenery(dungeon, phase);
        View {
            area,
            walls: walls(&dungeon.doors, &floor, &scenery),
            features: visible_features(&scenery, audience),
            tokens: visible_tokens(cast, audience),
            doors: visible_doors(dungeon, &floor, audience),
            room_labels: Vec::new(),
            phase_notes: phase_notes(phase, audience),
            ground: ground(dungeon, &floor),
            floor,
        }
    }

    /// How an open square is drawn: as ground or as floor.
    pub fn surface(&self, square: Point) -> Surface {
        if self.ground.contains(&square) {
            Surface::Ground
        } else {
            Surface::Floor
        }
    }
}

/// The open squares whose owner is drawn as outdoor ground.
fn ground(dungeon: &Dungeon, floor: &BTreeMap<Point, Owner>) -> BTreeSet<Point> {
    floor
        .iter()
        .filter(|(_, owner)| dungeon.surface(**owner) == Surface::Ground)
        .map(|(square, _)| *square)
        .collect()
}

/// The battle maps the dungeon has, in order: for each room that
/// `has_battle_map`, one per phase, or a single map if it has no phases.
pub fn battle_maps(dungeon: &Dungeon) -> Vec<Focus> {
    (0..dungeon.rooms.len())
        .filter(|room| dungeon.has_battle_map(*room))
        .flat_map(|room| {
            let phases = dungeon.rooms[room].phases.len();
            let phases: Vec<Option<usize>> = if phases == 0 {
                vec![None]
            } else {
                (0..phases).map(Some).collect()
            };
            phases.into_iter().map(move |phase| Focus { room, phase })
        })
        .collect()
}

/// Where a battle map's tokens come from: the room, and the phase.
pub fn cast<'a>(room: &'a PlacedRoom, phase: Option<&'a Phase>) -> Vec<&'a Contents> {
    std::iter::once(&room.contents)
        .chain(phase.map(|phase| &phase.contents))
        .collect()
}

/// Where features and interior walls come from: the map, every room, and the
/// phase.
pub fn scenery<'a>(dungeon: &'a Dungeon, phase: Option<&'a Phase>) -> Vec<&'a Contents> {
    std::iter::once(&dungeon.map.contents)
        .chain(dungeon.rooms.iter().map(|room| &room.contents))
        .chain(phase.map(|phase| &phase.contents))
        .collect()
}

/// The floor's boundary, except where a door opens it, plus interior walls.
fn walls(
    doors: &[PlacedDoor],
    floor: &BTreeMap<Point, Owner>,
    scenery: &[&Contents],
) -> BTreeSet<Edge> {
    let open_edges: BTreeSet<Edge> = doors
        .iter()
        .filter(|door| door.kind != DoorKind::Secret)
        .flat_map(|door| door.edges())
        .collect();
    let interior_walls = scenery
        .iter()
        .flat_map(|contents| &contents.walls)
        .flat_map(wall_edges);
    boundary_edges(floor)
        .filter(|edge| !open_edges.contains(edge))
        .chain(interior_walls)
        .collect()
}

fn visible_features(scenery: &[&Contents], audience: Audience) -> Vec<Feature> {
    scenery
        .iter()
        .flat_map(|contents| &contents.features)
        .filter(|feature| audience.shows_hidden() || !feature.hidden)
        .map(|feature| feature_as_seen(feature, audience))
        .collect()
}

/// A feature as the audience sees it: players see only `text` labels.
fn feature_as_seen(feature: &Feature, audience: Audience) -> Feature {
    let mut seen = feature.clone();
    if !audience.shows_hidden() && feature.kind != FeatureKind::Text {
        seen.label = None;
    }
    seen
}

fn visible_tokens(cast: &[&Contents], audience: Audience) -> Vec<Token> {
    cast.iter()
        .flat_map(|contents| &contents.tokens)
        .filter(|token| audience.shows_hidden() || !token.hidden)
        .cloned()
        .collect()
}

/// Doors the audience may see with visible floor on at least one side.
fn visible_doors(
    dungeon: &Dungeon,
    floor: &BTreeMap<Point, Owner>,
    audience: Audience,
) -> Vec<VisibleDoor> {
    dungeon
        .doors
        .iter()
        .filter(|door| audience.shows_hidden() || door.kind != DoorKind::Secret)
        .filter(|door| {
            door.edges()
                .flat_map(|edge| edge.sides())
                .any(|square| floor.contains_key(&square))
        })
        .map(|door| VisibleDoor {
            placed: door.clone(),
            outer_squares: outer_squares(&dungeon.rooms, door),
        })
        .collect()
}

/// For each of a door's edges, the side away from the door's room (for most
/// doors, the corridor), or the first side for a door with no room.
fn outer_squares(rooms: &[PlacedRoom], door: &PlacedDoor) -> Vec<Point> {
    door.edges()
        .map(|edge| {
            let [before, after] = edge.sides();
            match door.room {
                Some(room) if rooms[room].squares.contains(&before) => after,
                _ => before,
            }
        })
        .collect()
}

/// Where each room's number goes. Closed rooms have none: they are out of
/// play, and the key lists them apart.
fn room_labels(dungeon: &Dungeon) -> Vec<RoomLabel> {
    dungeon
        .rooms
        .iter()
        .zip(&dungeon.map.rooms)
        .filter(|(placed, _)| !placed.closed)
        .map(|(placed, room)| RoomLabel {
            square: placed.label,
            id: room.id.clone(),
        })
        .collect()
}

/// The phase's notes, for audiences that see hidden things.
fn phase_notes(phase: Option<&Phase>, audience: Audience) -> Vec<String> {
    phase
        .filter(|_| audience.shows_hidden())
        .map(|phase| phase.contents.notes.clone())
        .unwrap_or_default()
}

pub fn token_rect(token: &Token) -> Rect {
    Rect::new(
        token.at,
        Size {
            width: token.size,
            height: token.size,
        },
    )
}

/// Edges between an open square and a neighbour that is walled off from it.
fn boundary_edges(floor: &BTreeMap<Point, Owner>) -> impl Iterator<Item = Edge> + '_ {
    floor.iter().flat_map(move |(square, owner)| {
        square
            .neighbours()
            .into_iter()
            .filter(move |neighbour| walled(*owner, floor.get(neighbour)))
            .map(move |neighbour| Edge::between(*square, neighbour))
    })
}

/// Whether a wall separates a square from its neighbour: any change of
/// owner, except open ground meeting rock, where the ground just ends.
fn walled(owner: Owner, neighbour: Option<&Owner>) -> bool {
    match neighbour {
        Some(other) => *other != owner,
        None => owner != Owner::Outside,
    }
}

/// The unit edges along an interior wall.
fn wall_edges(wall: &Wall) -> Vec<Edge> {
    wall.corners
        .windows(2)
        .flat_map(|step| {
            let (from, to) = (step[0], step[1]);
            let start = Point::new(from.x.min(to.x), from.y.min(to.y));
            let (length, orientation) = if from.y == to.y {
                ((from.x - to.x).abs(), Orientation::Horizontal)
            } else {
                ((from.y - to.y).abs(), Orientation::Vertical)
            };
            (0..length).map(move |index| Edge {
                start: start + Edge::direction(orientation) * index,
                orientation,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::lay_out;
    use mapmaker_format::parse;

    fn battle_of_first_room(source: &str, audience: Audience) -> View {
        let dungeon = lay_out(parse(source).unwrap()).unwrap();
        let focus = Focus {
            room: 0,
            phase: None,
        };
        View::battle(&dungeon, focus, audience)
    }

    #[test]
    fn battle_maps_skip_closed_rooms() {
        let source = "room 1 \"Hall\" 0,0 4x4\n  phase \"P\"\n  phase \"Q\"\nroom 2 \"Office\" 4,0 4x4 battle\n  collapsed all\nroom 3 \"Yard\" 8,0 4x4 battle\n";
        let dungeon = lay_out(parse(source).unwrap()).unwrap();
        let expected = [
            Focus {
                room: 0,
                phase: Some(0),
            },
            Focus {
                room: 0,
                phase: Some(1),
            },
            Focus {
                room: 2,
                phase: None,
            },
        ];
        assert_eq!(battle_maps(&dungeon), expected);
    }

    fn door_kinds(view: &View) -> Vec<DoorKind> {
        view.doors.iter().map(|door| door.placed.kind).collect()
    }

    fn feature_labels(view: &View) -> Vec<Option<&str>> {
        view.features
            .iter()
            .map(|feature| feature.label.as_deref())
            .collect()
    }

    #[test]
    fn players_see_no_secret_doors() {
        let source = "room 1 \"A\" 0,0 4x4 battle\nroom 2 \"B\" 6,0 3x3\ncorridor 1.east@1 -> 2.west@1\ndoor 1.east@1 secret\n";
        let gm = battle_of_first_room(source, Audience::Gm);
        let players = battle_of_first_room(source, Audience::Players);
        // The arch is where the corridor meets room 2.
        assert_eq!(door_kinds(&gm), [DoorKind::Secret, DoorKind::Arch]);
        assert_eq!(door_kinds(&players), [DoorKind::Arch]);
    }

    #[test]
    fn players_see_only_text_labels() {
        let source = "room 1 \"A\" 0,0 4x4 battle\n  statue 1,1 \"Idol\"\n  text 2,2 \"Sign\"\n";
        let gm = battle_of_first_room(source, Audience::Gm);
        let players = battle_of_first_room(source, Audience::Players);
        assert_eq!(feature_labels(&gm), [Some("Idol"), Some("Sign")]);
        assert_eq!(feature_labels(&players), [None, Some("Sign")]);
    }

    fn overview(source: &str) -> View {
        View::overview(&lay_out(parse(source).unwrap()).unwrap())
    }

    #[test]
    fn outside_ground_has_no_wall_against_rock() {
        let view = overview("outside 0,0 3x2\n");
        assert!(view.walls.is_empty(), "{:?}", view.walls);
        assert_eq!(view.ground.len(), 6);
    }

    #[test]
    fn outside_ground_is_walled_off_from_rooms() {
        let view = overview("room 1 \"A\" 0,0 2x2\noutside 2,0 2x2\n");
        let shared = [0, 1].map(|y| Edge {
            start: Point::new(2, y),
            orientation: Orientation::Vertical,
        });
        assert!(shared.iter().all(|edge| view.walls.contains(edge)));
        // The ground's far side, against rock, has no wall.
        let far = Edge {
            start: Point::new(4, 0),
            orientation: Orientation::Vertical,
        };
        assert!(!view.walls.contains(&far));
    }

    #[test]
    fn outdoors_rooms_are_drawn_as_ground() {
        let view = overview("room 1 \"Yard\" 0,0 2x2 outdoors\nroom 2 \"Hall\" 2,0 2x2\n");
        let yard = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(x, y)| Point::new(x, y));
        assert_eq!(view.ground, BTreeSet::from(yard));
    }

    #[test]
    fn closed_rooms_have_no_number() {
        let view =
            overview("room 1 \"Hall\" 0,0 4x4\nroom 2 \"Office\" 4,0 4x4\n  collapsed all\n");
        let ids: Vec<&str> = view
            .room_labels
            .iter()
            .map(|label| label.id.as_str())
            .collect();
        assert_eq!(ids, ["1"]);
    }

    #[test]
    fn features_outside_the_area_stay_for_their_captions() {
        let source = "room 1 \"A\" 0,0 4x4 battle margin=1\n  statue 1,-2 \"Idol\"\n";
        let view = battle_of_first_room(source, Audience::Gm);
        assert_eq!(view.area.top(), -1);
        assert_eq!(feature_labels(&view), [Some("Idol")]);
    }

    /// The walls between corridor floor and `outside` ground.
    fn corridor_ground_walls(view: &View) -> Vec<Edge> {
        view.walls
            .iter()
            .filter(|edge| {
                let owners = edge.sides().map(|square| view.floor.get(&square).copied());
                owners.contains(&Some(Owner::Corridor)) && owners.contains(&Some(Owner::Outside))
            })
            .copied()
            .collect()
    }

    #[test]
    fn corridor_opens_onto_outside_ground_only_through_a_door() {
        let corridor = "outside 0,10 10x4\nroom 1 \"A\" 0,0 6x6\ncorridor 1.south@2 -> 2,9\n";
        let end = Edge {
            start: Point::new(2, 10),
            orientation: Orientation::Horizontal,
        };
        assert_eq!(corridor_ground_walls(&overview(corridor)), [end]);

        let with_arch = format!("{corridor}door 2,10 h arch\n");
        let dungeon = lay_out(parse(&with_arch).unwrap()).unwrap();
        assert!(dungeon.warnings.is_empty(), "{:?}", dungeon.warnings);
        assert!(corridor_ground_walls(&View::overview(&dungeon)).is_empty());
    }
}
