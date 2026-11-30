//! What a `.dungeon` file says, exactly as written. Coordinates inside a room
//! or phase are still relative to the room; turning them into map
//! coordinates is layout's job, not the parser's.

use crate::grid::{Point, Rect, Size};
use crate::vocab::{CellChar, DoorKind, FeatureKind, Orientation, Side};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Map {
    pub title: Option<String>,
    pub scale: Option<String>,
    pub notes: Vec<String>,
    pub rooms: Vec<Room>,
    pub corridors: Vec<Corridor>,
    /// Doors written at the top level. Doors written inside a room are in `Room::doors`.
    pub doors: Vec<Door>,
    /// Open ground from `outside` lines, in map coordinates.
    pub outside: Vec<Outside>,
    /// Features and walls outside any room, in map coordinates.
    pub contents: Contents,
}

/// What is inside a room, a phase, or the top level of the map. A battle map
/// shows its room's contents plus, for a phase map, that phase's contents.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Contents {
    pub features: Vec<Feature>,
    pub tokens: Vec<Token>,
    pub walls: Vec<Wall>,
    pub notes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Room {
    pub id: String,
    pub name: String,
    pub shape: Shape,
    /// Every `label` line, in order. Layout puts the number on the first; a
    /// room should have at most one, and checks report any after it. With
    /// none, layout picks a square.
    pub labels: Vec<Label>,
    pub battle: bool,
    /// Open to the sky (`outdoors`): drawn as ground rather than floor.
    pub outdoors: bool,
    /// Squares shown around the room on its battle maps.
    pub margin: i32,
    pub contents: Contents,
    pub phases: Vec<Phase>,
    pub doors: Vec<Door>,
    pub line: usize,
}

impl Room {
    pub fn has_battle_map(&self) -> bool {
        self.battle || !self.phases.is_empty()
    }

    /// The room's own contents, then each phase's.
    pub fn all_contents(&self) -> impl Iterator<Item = &Contents> {
        std::iter::once(&self.contents).chain(self.phases.iter().map(|phase| &phase.contents))
    }
}

/// A `label X,Y` line: the square, relative to the room, that the room's
/// number is drawn on in the GM overview.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Label {
    pub at: Point,
    pub line: usize,
}

/// Open ground outside any room, from an `outside` line.
#[derive(Clone, Debug, PartialEq)]
pub struct Outside {
    pub shape: Shape,
    pub line: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Phase {
    pub name: String,
    pub contents: Contents,
    pub line: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Rect(Rect),
    Circle {
        center: Point,
        radius: i32,
    },
    Polygon(Vec<Point>),
    /// Rows of characters with the first one at `origin`.
    Cells {
        origin: Point,
        rows: Vec<Vec<CellChar>>,
    },
    /// `all`: every square of the room the line is in. Layout replaces it
    /// with the room's shape; until then it has no squares.
    WholeRoom,
}

impl Shape {
    /// Every square of the shape: those whose centre lies inside it.
    pub fn squares(&self) -> Vec<Point> {
        match self {
            Shape::Rect(rect) => rect.squares().collect(),
            Shape::Circle { center, radius } => {
                Rect::new(
                    *center + Point::new(-radius, -radius),
                    Size {
                        width: 2 * radius,
                        height: 2 * radius,
                    },
                )
                .squares()
                .filter(|square| {
                    // Doubled coordinates keep the square's centre on whole numbers.
                    let dx = 2 * (square.x - center.x) + 1;
                    let dy = 2 * (square.y - center.y) + 1;
                    dx * dx + dy * dy <= 4 * radius * radius
                })
                .collect()
            }
            Shape::Polygon(corners) => match Rect::around(corners.iter().copied()) {
                Some(bounds) => bounds
                    .squares()
                    .filter(|square| polygon_contains_centre(corners, *square))
                    .collect(),
                None => Vec::new(),
            },
            Shape::Cells { origin, rows } => rows
                .iter()
                .zip(0..)
                .flat_map(|(row, y)| {
                    row.iter()
                        .zip(0..)
                        .filter(|(cell, _)| cell.is_floor())
                        .map(move |(_, x)| *origin + Point::new(x, y))
                })
                .collect(),
            Shape::WholeRoom => Vec::new(),
        }
    }

    /// The room's frame of reference: everything inside a room is placed
    /// relative to this rectangle's top-left corner. `None` for a shape with no
    /// squares.
    pub fn bounds(&self) -> Option<Rect> {
        match self {
            Shape::Rect(rect) => Some(*rect),
            Shape::Cells { origin, rows } => {
                let width = rows.iter().map(|row| row.len()).max().unwrap_or(0) as i32;
                (width > 0).then(|| {
                    Rect::new(
                        *origin,
                        Size {
                            width,
                            height: rows.len() as i32,
                        },
                    )
                })
            }
            Shape::Circle { .. } | Shape::Polygon(_) => Rect::around(self.squares()),
            Shape::WholeRoom => None,
        }
    }

    pub fn translate(&self, by: Point) -> Shape {
        match self {
            Shape::Rect(rect) => Shape::Rect(Rect::new(rect.origin + by, rect.size)),
            Shape::Circle { center, radius } => Shape::Circle {
                center: *center + by,
                radius: *radius,
            },
            Shape::Polygon(corners) => {
                Shape::Polygon(corners.iter().map(|corner| *corner + by).collect())
            }
            Shape::Cells { origin, rows } => Shape::Cells {
                origin: *origin + by,
                rows: rows.clone(),
            },
            Shape::WholeRoom => Shape::WholeRoom,
        }
    }
}

/// Even-odd test of the square's centre, in doubled coordinates so it stays whole.
fn polygon_contains_centre(corners: &[Point], square: Point) -> bool {
    let (px, py) = (2 * square.x as i64 + 1, 2 * square.y as i64 + 1);
    let edges = corners.iter().zip(corners.iter().cycle().skip(1));
    edges
        .filter(|(a, b)| {
            let (ax, ay, bx, by) = (
                2 * a.x as i64,
                2 * a.y as i64,
                2 * b.x as i64,
                2 * b.y as i64,
            );
            // The edge straddles the centre's row, and crosses it right of the centre.
            // (Multiplying out the division flips the comparison when the edge runs upward.)
            (ay > py) != (by > py) && (((px - ax) * (by - ay) < (bx - ax) * (py - ay)) == (by > ay))
        })
        .count()
        % 2
        == 1
}

/// A place on a room's wall: `2.east@3` is room 2's east wall, 3 squares from
/// its top. Inside a room the room may be left out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Anchor {
    pub room: Option<String>,
    pub side: Side,
    pub offset: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Waypoint {
    Anchor(Anchor),
    Square(Point),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Corridor {
    pub waypoints: Vec<Waypoint>,
    pub width: i32,
    pub line: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum DoorPosition {
    Anchor(Anchor),
    /// On the grid line from `start`, running down or right.
    Line {
        start: Point,
        orientation: Orientation,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Door {
    pub position: DoorPosition,
    pub kind: DoorKind,
    pub width: i32,
    pub line: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Feature {
    pub kind: FeatureKind,
    pub shape: Shape,
    pub label: Option<String>,
    /// Shown on GM maps only.
    pub hidden: bool,
    /// Stairs only.
    pub stairs: Stairs,
    pub line: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stairs {
    pub down: bool,
    /// The way you walk on them; `None` means along the longer side.
    pub toward: Option<Side>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Allegiance {
    Enemy,
    Ally,
    Npc,
    Neutral,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    pub id: String,
    pub name: Option<String>,
    /// Top-left square.
    pub at: Point,
    /// Width and height in squares.
    pub size: i32,
    pub allegiance: Allegiance,
    pub hidden: bool,
    pub line: usize,
}

/// A wall along grid lines, through grid corners.
#[derive(Clone, Debug, PartialEq)]
pub struct Wall {
    pub corners: Vec<Point>,
    pub line: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn circle_and_polygon_squares() {
        let circle = Shape::Circle {
            center: Point::new(0, 0),
            radius: 2,
        };
        // A radius-2 circle on a corner covers a 4×4 block minus its corners.
        assert_eq!(circle.squares().len(), 12);
        let triangle = Shape::Polygon(vec![Point::new(0, 0), Point::new(4, 0), Point::new(0, 4)]);
        let squares = triangle.squares();
        assert!(squares.contains(&Point::new(0, 0)));
        assert!(squares.contains(&Point::new(1, 1)));
        assert!(!squares.contains(&Point::new(2, 2)));
        assert!(!squares.contains(&Point::new(3, 3)));
    }
}
