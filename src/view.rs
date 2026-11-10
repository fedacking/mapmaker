//! What one map shows: the area it covers, the visible floor and walls, and
//! which features, tokens and doors are drawn. Both renderers (SVG and ASCII)
//! draw a `View`.
//!
//! The overview shows everything a GM needs and no tokens. A battle map shows
//! one room (plus a margin), its tokens, and optionally one phase's contents.
//! Player battle maps leave out hidden things: traps, `hidden` features and
//! tokens, labels, and corridors that leave the room through a secret door.

use std::collections::{BTreeMap, BTreeSet};

use mapmaker_format::grid::{Point, Rect, Size};
use mapmaker_format::model::{Contents, Feature, Token, Wall};
use mapmaker_format::vocab::{DoorKind, Orientation};

use crate::layout::{Dungeon, Edge, Owner, PlacedDoor};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Audience {
    Gm,
    Players,
}

/// The room a battle map is of, and the phase if any.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Focus {
    pub room: usize,
    pub phase: Option<usize>,
}

pub struct View<'a> {
    pub dungeon: &'a Dungeon,
    pub area: Rect,
    pub audience: Audience,
    pub focus: Option<Focus>,
    pub floor: BTreeMap<Point, Owner>,
    pub walls: BTreeSet<Edge>,
    /// Where features and interior walls come from.
    scenery: Vec<&'a Contents>,
    /// Where tokens come from.
    cast: Vec<&'a Contents>,
}

impl<'a> View<'a> {
    pub fn overview(dungeon: &'a Dungeon) -> Self {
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
        View::new(dungeon, area, Audience::Gm, None, floor, Vec::new())
    }

    pub fn battle(dungeon: &'a Dungeon, focus: Focus, audience: Audience) -> Self {
        let room = &dungeon.rooms[focus.room];
        let phase = focus.phase.map(|phase| &room.phases[phase].contents);
        let cast: Vec<&Contents> = std::iter::once(&room.contents).chain(phase).collect();
        let token_area = cast
            .iter()
            .flat_map(|contents| &contents.tokens)
            .map(token_rect);
        let area = token_area.fold(
            room.bounds.grow(dungeon.map.rooms[focus.room].margin),
            |area, token| area.union(&token),
        );
        let floor = dungeon.floor(|corridor| {
            audience == Audience::Players && corridor.secret_from.contains(&focus.room)
        });
        View::new(dungeon, area, audience, Some(focus), floor, cast)
    }

    fn new(
        dungeon: &'a Dungeon,
        area: Rect,
        audience: Audience,
        focus: Option<Focus>,
        floor: BTreeMap<Point, Owner>,
        cast: Vec<&'a Contents>,
    ) -> Self {
        let phase =
            focus.and_then(|focus| Some(&dungeon.rooms[focus.room].phases[focus.phase?].contents));
        let scenery: Vec<&Contents> = std::iter::once(&dungeon.map.contents)
            .chain(dungeon.rooms.iter().map(|room| &room.contents))
            .chain(phase)
            .collect();
        let open_edges: BTreeSet<Edge> = dungeon
            .doors
            .iter()
            .filter(|door| door.kind != DoorKind::Secret)
            .flat_map(|door| door.edges())
            .collect();
        let interior_walls = scenery
            .iter()
            .flat_map(|contents| &contents.walls)
            .flat_map(wall_edges);
        let walls = boundary_edges(&floor)
            .filter(|edge| !open_edges.contains(edge))
            .chain(interior_walls)
            .collect();
        View {
            dungeon,
            area,
            audience,
            focus,
            floor,
            walls,
            scenery,
            cast,
        }
    }

    pub fn shows_hidden(&self) -> bool {
        self.audience == Audience::Gm
    }

    pub fn features(&self) -> impl Iterator<Item = &'a Feature> + '_ {
        self.scenery
            .iter()
            .flat_map(|contents| &contents.features)
            .filter(|feature| self.shows_hidden() || !feature.hidden)
    }

    pub fn tokens(&self) -> impl Iterator<Item = &'a Token> + '_ {
        self.cast
            .iter()
            .flat_map(|contents| &contents.tokens)
            .filter(|token| self.shows_hidden() || !token.hidden)
    }

    /// Doors with visible floor on at least one side.
    pub fn doors(&self) -> impl Iterator<Item = &'a PlacedDoor> + '_ {
        self.dungeon.doors.iter().filter(|door| {
            door.edges()
                .flat_map(|edge| edge.sides())
                .any(|square| self.floor.contains_key(&square))
        })
    }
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

/// Edges between a floor square and a square with a different owner, or rock.
fn boundary_edges(floor: &BTreeMap<Point, Owner>) -> impl Iterator<Item = Edge> + '_ {
    floor.iter().flat_map(move |(square, owner)| {
        square
            .neighbours()
            .into_iter()
            .filter(move |neighbour| floor.get(neighbour) != Some(owner))
            .map(move |neighbour| Edge::between(*square, neighbour))
    })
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
