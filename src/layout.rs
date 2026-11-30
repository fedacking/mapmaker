//! Places a parsed map on the grid: which squares are floor and who owns
//! them, where corridors run, and which grid edges hold doors. Room contents
//! are moved from room-relative to map coordinates here.

use std::collections::{BTreeMap, BTreeSet};

use mapmaker_format::Diagnostic;
use mapmaker_format::grid::{Point, Rect, Size};
use mapmaker_format::model::*;
use mapmaker_format::vocab::{DoorKind, FeatureKind, FeatureLayer, Orientation, Side};

use crate::checks;

/// Who an open square belongs to. Walls are drawn between squares with
/// different owners, so two rooms side by side keep the wall between them,
/// while corridors that touch merge into one passage. The exception is where
/// `outside` ground meets rock: open ground just ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    Room(usize),
    Corridor,
    /// Open ground from `outside` lines that no room or corridor covers.
    Outside,
}

/// What an open square is, as the maps draw it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Surface {
    /// Indoor floor: rooms and corridors.
    Floor,
    /// Open ground under the sky: `outside` areas and `outdoors` rooms.
    Ground,
}

/// One square's length of grid line: the edge between two neighbouring squares.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Edge {
    /// The grid corner the edge starts at; it runs down or right from here.
    pub start: Point,
    pub orientation: Orientation,
}

impl Edge {
    /// The edge between two squares that share one.
    pub fn between(a: Point, b: Point) -> Edge {
        if a.y == b.y {
            Edge {
                start: Point::new(a.x.max(b.x), a.y),
                orientation: Orientation::Vertical,
            }
        } else {
            Edge {
                start: Point::new(a.x, a.y.max(b.y)),
                orientation: Orientation::Horizontal,
            }
        }
    }

    /// The squares on either side.
    pub fn sides(self) -> [Point; 2] {
        match self.orientation {
            Orientation::Vertical => [self.start + Point::new(-1, 0), self.start],
            Orientation::Horizontal => [self.start + Point::new(0, -1), self.start],
        }
    }

    /// The unit step along the edge.
    pub fn direction(orientation: Orientation) -> Point {
        match orientation {
            Orientation::Vertical => Point::new(0, 1),
            Orientation::Horizontal => Point::new(1, 0),
        }
    }
}

#[derive(Debug)]
pub struct PlacedRoom {
    pub squares: BTreeSet<Point>,
    /// The room's frame: contents were placed relative to its top-left corner.
    pub bounds: Rect,
    /// The square the room's number goes on.
    pub label: Point,
    /// In map coordinates, including features from `cells` characters.
    pub contents: Contents,
    /// In map coordinates.
    pub phases: Vec<Phase>,
    /// Collapsed terrain covers every square: the room is out of play, so the
    /// overview drops its number, the key lists it under "Closed", and it gets
    /// no battle map. The room's own contents and the top level count; phases
    /// don't.
    pub closed: bool,
}

impl PlacedRoom {
    /// The room's own contents, then each phase's.
    pub fn all_contents(&self) -> impl Iterator<Item = &Contents> {
        std::iter::once(&self.contents).chain(self.phases.iter().map(|phase| &phase.contents))
    }
}

#[derive(Debug)]
pub struct PlacedCorridor {
    pub squares: BTreeSet<Point>,
    /// Indices of rooms it leaves through a secret door. Players in those
    /// rooms don't see it.
    pub secret_from: Vec<usize>,
    /// Indices of the rooms at its ends.
    pub joins: Vec<usize>,
    pub line: usize,
}

#[derive(Clone, Debug)]
pub struct PlacedDoor {
    /// The first edge's start corner; the door covers `width` edges from here.
    pub start: Point,
    pub orientation: Orientation,
    pub width: i32,
    pub kind: DoorKind,
    /// An opening made where a corridor meets a room with no `door` line.
    pub implicit: bool,
    /// For doors on a wall spot: the room's side of the door.
    pub room: Option<usize>,
    pub line: usize,
}

impl PlacedDoor {
    pub fn edges(&self) -> impl Iterator<Item = Edge> + '_ {
        let step = Edge::direction(self.orientation);
        (0..self.width).map(move |index| Edge {
            start: self.start + step * index,
            orientation: self.orientation,
        })
    }
}

#[derive(Debug)]
pub struct Dungeon {
    pub map: Map,
    /// In the same order as `map.rooms`.
    pub rooms: Vec<PlacedRoom>,
    pub corridors: Vec<PlacedCorridor>,
    pub doors: Vec<PlacedDoor>,
    /// Squares of every `outside` area, whether or not a room covers them.
    pub outside: BTreeSet<Point>,
    pub warnings: Vec<Diagnostic>,
}

impl Dungeon {
    pub fn room_index(&self, id: &str) -> Option<usize> {
        self.map.rooms.iter().position(|room| room.id == id)
    }

    /// Whether the room at this index gets battle maps: it asks for them
    /// (`battle` or phases) and is not closed, since a closed room is out of
    /// play.
    pub fn has_battle_map(&self, room: usize) -> bool {
        self.map.rooms[room].has_battle_map() && !self.rooms[room].closed
    }

    /// Every open square and its owner, leaving out corridors for which
    /// `hide` is true. Rooms cover corridors, and both cover `outside`
    /// ground. Where rooms overlap, the earlier room owns the square.
    pub fn floor(&self, hide: impl Fn(&PlacedCorridor) -> bool) -> BTreeMap<Point, Owner> {
        let outside_squares = self.outside.iter().map(|square| (*square, Owner::Outside));
        let corridors = self.corridors.iter().filter(|corridor| !hide(corridor));
        let corridor_squares = corridors.flat_map(|corridor| {
            corridor
                .squares
                .iter()
                .map(|square| (*square, Owner::Corridor))
        });
        let room_squares = self
            .rooms
            .iter()
            .enumerate()
            .rev()
            .flat_map(|(index, room)| {
                room.squares
                    .iter()
                    .map(move |square| (*square, Owner::Room(index)))
            });
        // Later entries win when collecting, so rooms go last, earliest room last of all.
        outside_squares
            .chain(corridor_squares)
            .chain(room_squares)
            .collect()
    }

    /// How a square with this owner is drawn.
    pub fn surface(&self, owner: Owner) -> Surface {
        match owner {
            Owner::Outside => Surface::Ground,
            Owner::Room(index) if self.map.rooms[index].outdoors => Surface::Ground,
            Owner::Room(_) | Owner::Corridor => Surface::Floor,
        }
    }
}

pub fn lay_out(map: Map) -> Result<Dungeon, Vec<Diagnostic>> {
    let rooms: Vec<PlacedRoom> = map
        .rooms
        .iter()
        .map(|room| place_room(room, &map.contents))
        .collect::<Result<_, _>>()
        .map_err(|error| vec![error])?;
    let mut errors = checks::duplicate_ids(&map);
    errors.extend(checks::repeated_labels(&map));
    errors.extend(checks::diagonal_walls(&map));

    let mut doors = Vec::new();
    let top_level_doors = map.doors.iter().map(|door| (door, None));
    let room_doors = map
        .rooms
        .iter()
        .enumerate()
        .flat_map(|(index, room)| room.doors.iter().map(move |door| (door, Some(index))));
    for (door, enclosing) in top_level_doors.chain(room_doors) {
        match place_door(&map, &rooms, door, enclosing) {
            Ok(placed) => doors.push(placed),
            Err(error) => errors.push(error),
        }
    }
    let mut corridors = Vec::new();
    let mut openings = Vec::new();
    for corridor in &map.corridors {
        match place_corridor(&map, &rooms, &doors, corridor) {
            Ok((placed, corridor_openings)) => {
                corridors.push(placed);
                openings.extend(corridor_openings);
            }
            Err(error) => errors.push(error),
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    doors.extend(openings);
    let outside = outside_squares(&map);
    let mut dungeon = Dungeon {
        map,
        rooms,
        corridors,
        doors,
        outside,
        warnings: Vec::new(),
    };
    dungeon.warnings = checks::warnings(&dungeon);
    Ok(dungeon)
}

/// Every square of every `outside` area.
fn outside_squares(map: &Map) -> BTreeSet<Point> {
    map.outside
        .iter()
        .flat_map(|outside| outside.shape.squares())
        .collect()
}

/// The room in map coordinates. `top_level` is the map's own contents: its
/// terrain can keep the room's number off squares, and its collapsed terrain
/// can close the room.
fn place_room(room: &Room, top_level: &Contents) -> Result<PlacedRoom, Diagnostic> {
    let squares: BTreeSet<Point> = room.shape.squares().into_iter().collect();
    let bounds = room
        .shape
        .bounds()
        .filter(|_| !squares.is_empty())
        .ok_or_else(|| {
            Diagnostic::new(room.line, format!("room {} has no floor squares", room.id))
        })?;
    let origin = bounds.origin;
    let mut contents = place_contents(&room.contents, origin, &room.shape);
    contents.features.extend(cell_features(room));
    let label = room
        .labels
        .first()
        .map(|label| label.at + origin)
        .unwrap_or_else(|| default_label(&squares, &bounds, &contents, top_level));
    let phases = room
        .phases
        .iter()
        .map(|phase| Phase {
            contents: place_contents(&phase.contents, origin, &room.shape),
            ..phase.clone()
        })
        .collect();
    let closed = is_closed(&squares, &contents, top_level);
    Ok(PlacedRoom {
        squares,
        bounds,
        label,
        contents,
        phases,
        closed,
    })
}

/// Whether collapsed terrain, from the room's own contents or the top level,
/// covers every one of the room's squares.
fn is_closed(squares: &BTreeSet<Point>, own: &Contents, top_level: &Contents) -> bool {
    squares.is_subset(&collapsed_squares(&[own, top_level]))
}

/// Every square that collapsed terrain in these contents covers.
pub fn collapsed_squares(contents: &[&Contents]) -> BTreeSet<Point> {
    contents
        .iter()
        .flat_map(|contents| &contents.features)
        .filter(|feature| feature.kind == FeatureKind::Collapsed)
        .flat_map(|feature| feature.shape.squares())
        .collect()
}

/// A room's or phase's contents in map coordinates: moved by the room's
/// origin, with `all` replaced by the room's own shape.
fn place_contents(contents: &Contents, by: Point, room_shape: &Shape) -> Contents {
    Contents {
        features: contents
            .features
            .iter()
            .map(|feature| Feature {
                shape: place_shape(&feature.shape, by, room_shape),
                ..feature.clone()
            })
            .collect(),
        tokens: contents
            .tokens
            .iter()
            .map(|token| Token {
                at: token.at + by,
                ..token.clone()
            })
            .collect(),
        walls: contents
            .walls
            .iter()
            .map(|wall| Wall {
                corners: wall.corners.iter().map(|corner| *corner + by).collect(),
                line: wall.line,
            })
            .collect(),
        notes: contents.notes.clone(),
    }
}

fn place_shape(shape: &Shape, by: Point, room_shape: &Shape) -> Shape {
    match shape {
        Shape::WholeRoom => room_shape.clone(),
        other => other.translate(by),
    }
}

/// One-square features for the terrain characters in a `cells` room's rows.
fn cell_features(room: &Room) -> Vec<Feature> {
    let Shape::Cells { origin, rows } = &room.shape else {
        return Vec::new();
    };
    let squares = rows.iter().zip(0..).flat_map(|(row, y)| {
        row.iter()
            .zip(0..)
            .map(move |(cell, x)| (*cell, Point::new(x, y)))
    });
    squares
        .filter_map(|(cell, offset)| {
            Some(Feature {
                kind: cell.feature()?,
                shape: Shape::Rect(Rect::new(
                    *origin + offset,
                    Size {
                        width: 1,
                        height: 1,
                    },
                )),
                label: None,
                hidden: false,
                stairs: Stairs::default(),
                line: room.line,
            })
        })
        .collect()
}

/// The square for a room's number when it has no `label` line. Floor squares
/// are compared on each rule in turn, the next one breaking ties:
/// 1. clear of everything in [`number_blockers`]: objects, captions and
///    terrain that `keeps_number_off`, the room's own or the top level's;
/// 2. fewest of the four squares beside it off the room's floor;
/// 3. fewest of the four diagonal squares off the room's floor;
/// 4. nearest the centre of the room's bounds;
/// 5. first in reading order (row by row, left to right).
///
/// The number is a disc about one square across, so it crosses a wall beside
/// its square but clears a corner that only touches the square diagonally.
/// In a rectangle the winner is the clear square nearest the centre that is
/// off the edge (where doors go); in an L-shaped or ragged room the rules keep
/// the number out of the bends, and in an L with arms two squares wide they
/// put it on the square where the arms meet. Being blocked only ranks a
/// square last: in a room whose whole floor is `void`, the number still goes
/// in the room, because the GM needs it and there is nowhere else to put it.
fn default_label(
    squares: &BTreeSet<Point>,
    bounds: &Rect,
    own: &Contents,
    top_level: &Contents,
) -> Point {
    let blocked = number_blockers(own, top_level);
    // Doubled coordinates put the room's centre and each square's centre on whole numbers.
    let centre = Point::new(
        2 * bounds.left() + bounds.size.width,
        2 * bounds.top() + bounds.size.height,
    );
    squares
        .iter()
        .copied()
        .min_by_key(|square| LabelFit {
            blocked: blocked.contains(square),
            rock: rock_around(*square, squares),
            distance: squared_length(Point::new(2 * square.x + 1, 2 * square.y + 1) - centre),
        })
        .unwrap_or(bounds.origin)
}

/// How well a square suits a room's number, for [`default_label`]. Smaller is
/// better, compared field by field in order.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct LabelFit {
    blocked: bool,
    rock: RockAround,
    /// From the centre of the room's bounds, squared and in half squares.
    distance: i32,
}

/// How many of a square's eight neighbours are off the floor, the four beside
/// it first: their walls are the ones a room number would cross.
#[derive(Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
struct RockAround {
    beside: usize,
    diagonal: usize,
}

fn rock_around(square: Point, floor: &BTreeSet<Point>) -> RockAround {
    let diagonals = [
        Point::new(-1, -1),
        Point::new(1, -1),
        Point::new(1, 1),
        Point::new(-1, 1),
    ]
    .map(|offset| square + offset);
    RockAround {
        beside: count_off_floor(square.neighbours(), floor),
        diagonal: count_off_floor(diagonals, floor),
    }
}

fn count_off_floor(squares: [Point; 4], floor: &BTreeSet<Point>) -> usize {
    squares
        .into_iter()
        .filter(|square| !floor.contains(square))
        .count()
}

/// Every square the room's number should stay off: the squares where it would
/// hide something ([`hidden_by_number`]) and terrain that `keeps_number_off`,
/// the room's own or the top level's.
fn number_blockers(own: &Contents, top_level: &Contents) -> BTreeSet<Point> {
    let terrain = [own, top_level]
        .into_iter()
        .flat_map(|contents| &contents.features)
        .filter(|feature| keeps_number_off(feature.kind))
        .flat_map(|feature| feature.shape.squares());
    hidden_by_number(own).into_iter().chain(terrain).collect()
}

/// The squares a room number would hide something on: each object's squares,
/// the row under it where its caption is written, and the squares a terrain
/// caption covers.
pub fn hidden_by_number(contents: &Contents) -> BTreeSet<Point> {
    let objects = contents
        .features
        .iter()
        .filter(|feature| feature.kind.layer() == FeatureLayer::Object)
        .flat_map(|feature| {
            let bounds = feature.shape.bounds();
            let caption_row = bounds
                .zip(feature.label.as_deref())
                .map(|(bounds, caption)| caption_area(bounds, caption));
            bounds
                .into_iter()
                .chain(caption_row)
                .flat_map(|rect| rect.squares())
        });
    let terrain_captions = contents
        .features
        .iter()
        .filter_map(|feature| {
            let row = terrain_caption_row(feature)?;
            Some(text_area(row, feature.label.as_deref()?))
        })
        .flat_map(|rect| rect.squares());
    objects.chain(terrain_captions).collect()
}

/// Terrain the room's number is not put on, because a number there would
/// read as standing in it: a `void` is a drop, and `collapsed` space is out of
/// play. `pit` is left out so that existing maps keep their numbers where
/// they are. This is a preference, not a rule: in a room with no other floor,
/// `default_label` puts the number on the void anyway.
fn keeps_number_off(kind: FeatureKind) -> bool {
    matches!(kind, FeatureKind::Void | FeatureKind::Collapsed)
}

/// Roughly how many squares a feature caption covers, at the size the SVG
/// draws captions.
const CAPTION_SQUARES_PER_CHARACTER: f32 = 0.2;

/// The row under an object where its caption is written, as wide as the text.
fn caption_area(object: Rect, caption: &str) -> Rect {
    let row_under = Rect::new(
        Point::new(object.left(), object.bottom()),
        Size {
            width: object.size.width,
            height: 1,
        },
    );
    text_area(row_under, caption)
}

/// Where a terrain feature's caption is written, if it has one: the lowest
/// row that has squares of its shape, from the leftmost to the rightmost of
/// those squares. The caption is centred on this span, so it sits on the
/// terrain even where the shape's bounding box reaches further (a `cells`
/// room's rock rows). The SVG writes the caption here and the room number
/// keeps off it.
pub fn terrain_caption_row(feature: &Feature) -> Option<Rect> {
    if feature.kind.layer() != FeatureLayer::Terrain || feature.label.is_none() {
        return None;
    }
    let squares = feature.shape.squares();
    let last_row = squares.iter().map(|square| square.y).max()?;
    Rect::around(squares.into_iter().filter(|square| square.y == last_row))
}

/// The squares a caption centred on `row` covers: the row, widened to the
/// text where the text is longer.
fn text_area(row: Rect, caption: &str) -> Rect {
    let text_width = (caption.chars().count() as f32 * CAPTION_SQUARES_PER_CHARACTER).ceil() as i32;
    let width = text_width.max(row.size.width);
    let left = row.left() + (row.size.width - width).div_euclid(2);
    Rect::new(Point::new(left, row.top()), Size { width, height: 1 })
}

fn squared_length(offset: Point) -> i32 {
    offset.x * offset.x + offset.y * offset.y
}

/// Where a wall spot meets its room.
struct Opening {
    room: usize,
    /// The edge the door sits on, for the first square of the opening.
    door: Edge,
    /// Top-left of the corridor's first block, just outside the room's bounds.
    block: Point,
    exit: Axis,
    /// Squares between the bounds and the actual wall, for round or ragged rooms.
    stub: Vec<Point>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Axis {
    Horizontal,
    Vertical,
}

fn outward(side: Side) -> Point {
    match side {
        Side::North => Point::new(0, -1),
        Side::South => Point::new(0, 1),
        Side::East => Point::new(1, 0),
        Side::West => Point::new(-1, 0),
    }
}

/// The direction offsets are counted along a side.
fn along(side: Side) -> Point {
    match side {
        Side::North | Side::South => Point::new(1, 0),
        Side::East | Side::West => Point::new(0, 1),
    }
}

fn open(
    map: &Map,
    rooms: &[PlacedRoom],
    anchor: &Anchor,
    enclosing: Option<usize>,
    width: i32,
    line: usize,
) -> Result<Opening, Diagnostic> {
    let room = match (&anchor.room, enclosing) {
        (Some(id), _) => map
            .rooms
            .iter()
            .position(|room| room.id == *id)
            .ok_or_else(|| Diagnostic::new(line, format!("unknown room `{id}`")))?,
        (None, Some(enclosing)) => enclosing,
        (None, None) => {
            return Err(Diagnostic::new(
                line,
                "outside a room, a wall spot needs its room, like `2.east@3`",
            ));
        }
    };
    let placed = &rooms[room];
    let bounds = placed.bounds;
    let (side, offset) = (anchor.side, anchor.offset);
    let length = match side {
        Side::North | Side::South => bounds.size.width,
        Side::East | Side::West => bounds.size.height,
    };
    if offset < 0 || offset + width > length {
        return Err(Diagnostic::new(
            line,
            format!(
                "{}@{offset}: the offset must be from 0 to {} (the wall is {length} squares long and the opening {width} wide)",
                side.as_ref(),
                length - width
            ),
        ));
    }
    let first_outside = match side {
        Side::North => Point::new(bounds.left() + offset, bounds.top() - 1),
        Side::South => Point::new(bounds.left() + offset, bounds.bottom()),
        Side::East => Point::new(bounds.right(), bounds.top() + offset),
        Side::West => Point::new(bounds.left() - 1, bounds.top() + offset),
    };
    let (out, lane) = (outward(side), along(side));
    // The squares across the opening, `depth` squares in from just outside the bounds.
    let lanes: Vec<Point> = (0..width)
        .map(|index| first_outside + lane * index)
        .collect();
    let max_depth = bounds.size.width.max(bounds.size.height);
    // Walk inward until the whole opening is on the room's floor.
    let depth = (1..=max_depth)
        .find(|depth| {
            lanes
                .iter()
                .all(|square| placed.squares.contains(&(*square - out * *depth)))
        })
        .ok_or_else(|| {
            Diagnostic::new(
                line,
                format!(
                    "{}@{offset}: no floor of room {} along that line",
                    side.as_ref(),
                    map.rooms[room].id
                ),
            )
        })?;
    let pointing_back = out.x < 0 || out.y < 0;
    Ok(Opening {
        room,
        door: Edge::between(
            first_outside - out * (depth - 1),
            first_outside - out * depth,
        ),
        block: if pointing_back {
            first_outside + out * (width - 1)
        } else {
            first_outside
        },
        exit: if lane.x == 0 {
            Axis::Horizontal
        } else {
            Axis::Vertical
        },
        stub: (1..depth)
            .flat_map(|step| lanes.iter().map(move |square| *square - out * step))
            .collect(),
    })
}

fn place_door(
    map: &Map,
    rooms: &[PlacedRoom],
    door: &Door,
    enclosing: Option<usize>,
) -> Result<PlacedDoor, Diagnostic> {
    let (start, orientation, room) = match &door.position {
        DoorPosition::Anchor(anchor) => {
            let opening = open(map, rooms, anchor, enclosing, door.width, door.line)?;
            (
                opening.door.start,
                opening.door.orientation,
                Some(opening.room),
            )
        }
        DoorPosition::Line { start, orientation } => {
            let origin = enclosing.map_or(Point::default(), |room| rooms[room].bounds.origin);
            (*start + origin, *orientation, None)
        }
    };
    Ok(PlacedDoor {
        start,
        orientation,
        width: door.width,
        kind: door.kind,
        implicit: false,
        room,
        line: door.line,
    })
}

/// A corridor's path point: the top-left of a width×width block.
struct Stop {
    at: Point,
    /// For wall spots: the axis the corridor must leave or arrive along.
    exit: Option<Axis>,
}

/// The corridor, plus openings where it meets rooms that have no `door` there.
fn place_corridor(
    map: &Map,
    rooms: &[PlacedRoom],
    doors: &[PlacedDoor],
    corridor: &Corridor,
) -> Result<(PlacedCorridor, Vec<PlacedDoor>), Diagnostic> {
    let width = corridor.width;
    let mut stops = Vec::new();
    let mut squares = BTreeSet::new();
    let mut openings = Vec::new();
    let mut placed = PlacedCorridor {
        squares: BTreeSet::new(),
        secret_from: Vec::new(),
        joins: Vec::new(),
        line: corridor.line,
    };
    for waypoint in &corridor.waypoints {
        let anchor = match waypoint {
            Waypoint::Square(at) => {
                stops.push(Stop {
                    at: *at,
                    exit: None,
                });
                continue;
            }
            Waypoint::Anchor(anchor) => anchor,
        };
        let opening = open(map, rooms, anchor, None, width, corridor.line)?;
        stops.push(Stop {
            at: opening.block,
            exit: Some(opening.exit),
        });
        squares.extend(opening.stub.iter().copied());
        placed.joins.push(opening.room);
        let door = doors
            .iter()
            .find(|door| door.room == Some(opening.room) && door.start == opening.door.start);
        match door {
            Some(door) if door.kind == DoorKind::Secret => placed.secret_from.push(opening.room),
            Some(_) => {}
            None => openings.push(PlacedDoor {
                start: opening.door.start,
                orientation: opening.door.orientation,
                width,
                kind: DoorKind::Arch,
                implicit: true,
                room: Some(opening.room),
                line: corridor.line,
            }),
        }
    }
    let path = route(&stops);
    for (from, to) in path.iter().zip(path.iter().skip(1)) {
        let corner = Point::new(from.x.min(to.x), from.y.min(to.y));
        let size = Size {
            width: (from.x - to.x).abs() + width,
            height: (from.y - to.y).abs() + width,
        };
        squares.extend(Rect::new(corner, size).squares());
    }
    if let [only] = path.as_slice() {
        squares.extend(
            Rect::new(
                *only,
                Size {
                    width,
                    height: width,
                },
            )
            .squares(),
        );
    }
    placed.squares = squares;
    Ok((placed, openings))
}

/// Joins the stops with horizontal and vertical runs. A wall spot is left and
/// reached along its exit axis; two wall spots facing the same axis get a Z.
fn route(stops: &[Stop]) -> Vec<Point> {
    let mut path = vec![stops[0].at];
    for (from, to) in stops.iter().zip(stops.iter().skip(1)) {
        let (a, b) = (from.at, to.at);
        if a.x != b.x && a.y != b.y {
            path.extend(match (from.exit, to.exit) {
                (Some(Axis::Horizontal), Some(Axis::Horizontal)) => {
                    let middle = (a.x + b.x).div_euclid(2);
                    vec![Point::new(middle, a.y), Point::new(middle, b.y)]
                }
                (Some(Axis::Vertical), Some(Axis::Vertical)) => {
                    let middle = (a.y + b.y).div_euclid(2);
                    vec![Point::new(a.x, middle), Point::new(b.x, middle)]
                }
                (Some(Axis::Horizontal), _) | (None, Some(Axis::Vertical)) | (None, None) => {
                    vec![Point::new(b.x, a.y)]
                }
                (Some(Axis::Vertical), _) | (None, Some(Axis::Horizontal)) => {
                    vec![Point::new(a.x, b.y)]
                }
            });
        }
        path.push(b);
    }
    path.dedup();
    path
}

#[cfg(test)]
mod tests {
    use super::*;
    use mapmaker_format::parse;

    fn dungeon(source: &str) -> Dungeon {
        lay_out(parse(source).unwrap()).unwrap()
    }

    fn feature_squares(feature: &Feature) -> BTreeSet<Point> {
        feature.shape.squares().into_iter().collect()
    }

    #[test]
    fn corridor_between_rooms_gets_openings() {
        let dungeon =
            dungeon("room 1 \"A\" 0,0 4x4\nroom 2 \"B\" 10,6 4x4\ncorridor 1.east@1 -> 2.west@2\n");
        assert!(dungeon.warnings.is_empty(), "{:?}", dungeon.warnings);
        let floor = dungeon.floor(|_| false);
        assert_eq!(floor.get(&Point::new(4, 1)), Some(&Owner::Corridor));
        assert_eq!(floor.get(&Point::new(9, 8)), Some(&Owner::Corridor));
        let openings: Vec<(Point, Orientation)> = dungeon
            .doors
            .iter()
            .map(|door| (door.start, door.orientation))
            .collect();
        assert_eq!(
            openings,
            [
                (Point::new(4, 1), Orientation::Vertical),
                (Point::new(10, 8), Orientation::Vertical)
            ]
        );
    }

    #[test]
    fn rooms_cover_outside_ground() {
        let dungeon = dungeon("outside 0,0 10x10\nroom 1 \"A\" 2,2 3x3\n");
        let floor = dungeon.floor(|_| false);
        assert_eq!(floor.get(&Point::new(2, 2)), Some(&Owner::Room(0)));
        assert_eq!(floor.get(&Point::new(0, 0)), Some(&Owner::Outside));
        assert_eq!(floor.get(&Point::new(12, 0)), None);
    }

    #[test]
    fn all_covers_the_whole_room_in_the_room_and_its_phases() {
        let dungeon =
            dungeon("room 1 \"A\" circle 10,10 r3\n  water all\n  phase \"P\"\n    mud all\n");
        let room = &dungeon.rooms[0];
        let base = feature_squares(&room.contents.features[0]);
        let phase = feature_squares(&room.phases[0].contents.features[0]);
        assert_eq!(base, room.squares);
        assert_eq!(phase, room.squares);
    }

    #[test]
    fn the_room_number_stays_off_a_void() {
        let dungeon = dungeon("room 1 \"A\" 0,0 6x4\n  void 1,1 4x2\n");
        let room = &dungeon.rooms[0];
        let void = room.contents.features[0].shape.squares();
        assert!(!void.contains(&room.label), "{:?}", room.label);
    }

    #[test]
    fn the_room_number_stays_off_top_level_collapse() {
        let dungeon = dungeon("room 1 \"A\" 0,0 4x4\ncollapsed 0,0 4x3\n");
        let room = &dungeon.rooms[0];
        let collapse = Rect::new(
            Point::new(0, 0),
            Size {
                width: 4,
                height: 3,
            },
        );
        assert!(!collapse.contains(room.label), "{:?}", room.label);
    }

    fn closed(source: &str) -> bool {
        dungeon(source).rooms[0].closed
    }

    #[test]
    fn a_room_full_of_collapse_is_closed() {
        assert!(closed("room 1 \"A\" circle 5,5 r3\n  collapsed all\n"));
        assert!(!closed("room 1 \"A\" 0,0 4x4\n  collapsed 0,0 4x3\n"));
        assert!(closed("room 1 \"A\" 2,2 4x4\ncollapsed 0,0 8x8\n"));
        assert!(!closed(
            "room 1 \"A\" 0,0 4x4\n  phase \"Cave-in\"\n    collapsed all\n"
        ));
        assert!(!closed("room 1 \"A\" 0,0 4x4\n"));
    }

    #[test]
    fn the_room_number_stays_off_a_terrain_caption() {
        let dungeon = dungeon("room 1 \"A\" 0,0 6x4\n  water 0,0 6x2 \"Pool\"\n");
        let room = &dungeon.rooms[0];
        let water = room.contents.features[0].shape.bounds().unwrap();
        let caption_row = water.bottom() - 1;
        assert_ne!(room.label.y, caption_row, "{:?}", room.label);
    }

    /// A room with no floor but void still gets its number, on the square the
    /// other rules rank best: the GM still needs the number.
    #[test]
    fn a_room_that_is_all_void_still_gets_its_number() {
        let dungeon = dungeon("room 1 \"A\" 0,0 3x3\n  void all\n");
        let room = &dungeon.rooms[0];
        assert!(room.squares.contains(&room.label), "{:?}", room.label);
        assert_eq!(room.label, Point::new(1, 1));
    }

    #[test]
    fn round_room_gets_a_stub() {
        let dungeon = dungeon(
            "room 1 \"A\" circle 5,5 r3\nroom 2 \"B\" 12,2 2x2\ncorridor 1.east@0 -> 2.west@0\n",
        );
        let door = &dungeon.doors[0];
        assert!(
            door.start.x < 8,
            "door should sit on the curve, inside the bounds"
        );
        assert!(
            dungeon.corridors[0]
                .squares
                .contains(&Point::new(door.start.x, door.start.y))
        );
    }

    #[test]
    fn room_number_stays_out_of_the_bend_of_an_l() {
        let dungeon = dungeon("room 23 \"Offices\" poly 0,0 14,0 14,6 6,6 6,14 0,14\n");
        let room = &dungeon.rooms[0];
        assert_eq!(room.label, Point::new(6, 4));
        assert_eq!(
            rock_around(room.label, &room.squares),
            RockAround::default()
        );
    }

    /// The blocked squares come first, and the rock around a square still
    /// ranks the clear ones: with a void over 6,4, the number goes to the
    /// nearest clear square with floor all around it, not to a void or a wall.
    #[test]
    fn room_number_keeps_off_a_void_and_out_of_the_bend() {
        let dungeon =
            dungeon("room 23 \"Offices\" poly 0,0 14,0 14,6 6,6 6,14 0,14\n  void 5,3 3x3\n");
        let room = &dungeon.rooms[0];
        assert_eq!(room.label, Point::new(4, 6));
        assert_eq!(
            rock_around(room.label, &room.squares),
            RockAround::default()
        );
    }

    #[test]
    fn room_number_in_a_narrow_l_goes_where_the_arms_meet() {
        // Arms two squares wide: no square has all eight neighbours on the floor.
        // Square 1,1 is the only one with floor on all four sides; its one rock
        // neighbour is diagonal, at the inner corner, out of the number's reach.
        let dungeon = dungeon("room 1 \"Corner\" poly 0,0 6,0 6,2 2,2 2,6 0,6\n");
        let room = &dungeon.rooms[0];
        assert_eq!(room.label, Point::new(1, 1));
        assert_eq!(
            rock_around(room.label, &room.squares),
            RockAround {
                beside: 0,
                diagonal: 1
            }
        );
    }

    #[test]
    fn offsets_past_the_wall_are_errors() {
        let errors = lay_out(parse("room 1 \"A\" 0,0 4x4\ndoor 1.east@4\n").unwrap()).unwrap_err();
        assert!(errors[0].message.contains("from 0 to 3"));
    }

    #[test]
    fn room_doors_default_to_their_room() {
        let dungeon = dungeon(
            "room 1 \"A\" 2,2 4x4\n  door south@1\n  door 0,1 v secret\nroom 2 \"B\" 2,6 4x4\nroom 3 \"C\" -2,2 4x4\n",
        );
        assert_eq!(dungeon.doors[0].start, Point::new(3, 6));
        assert_eq!(dungeon.doors[1].start, Point::new(2, 3));
    }
}
