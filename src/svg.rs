//! SVG output. Maps are drawn in grid units (one unit per square); the
//! document's width and height scale that to pixels.

use std::collections::{BTreeMap, BTreeSet};

use mapmaker_format::grid::{Point, Rect};
use mapmaker_format::model::{Allegiance, Feature, Room, Token};
use mapmaker_format::vocab::{DoorKind, FeatureKind, FeatureLayer, Orientation, Side};
use strum::IntoEnumIterator;
use svg::Document;
use svg::node::element::path::Data;
use svg::node::element::{
    Circle, ClipPath, Definitions, Group, Line, Path, Pattern, Rectangle, Text,
};

use crate::layout::{Dungeon, Edge, PlacedDoor, Surface, terrain_caption_row};
use crate::view::{Audience, Focus, View};

const PAPER: &str = "#f3eee1";
const FLOOR: &str = "#fdfcf8";
const GROUND: &str = "#dde3c8";
const INK: &str = "#26231f";
const MUTED: &str = "#5c564c";
const HATCH: &str = "#b9b19d";
const FONT: &str = "Georgia, 'Times New Roman', serif";
const WALL_WIDTH: f32 = 0.25;

pub fn overview(dungeon: &Dungeon, pixels_per_square: u32) -> Document {
    let view = View::overview(dungeon);
    let area = view.area;
    let key_left = area.right() as f32 + 1.5;
    let (key, key_bottom) = room_key(dungeon, key_left, area.top() as f32 + 0.8);
    let title = dungeon.map.title.as_deref().unwrap_or("Dungeon");
    let (left, top) = (area.left() as f32, area.top() as f32 - 3.0);
    let (right, bottom) = (
        key_left + KEY_WIDTH + 1.0,
        (area.bottom() as f32).max(key_bottom) + 1.0,
    );
    document(left, top, right, bottom, pixels_per_square)
        .add(map(&view, "#ddd6c6"))
        .add(frame(area))
        .add(room_numbers(&view))
        .add(text(title, left, area.top() as f32 - 1.5, 1.2).set("font-weight", "bold"))
        .add(
            text(
                &format!("GM map · {}", scale(dungeon)),
                left,
                area.top() as f32 - 0.5,
                0.5,
            )
            .set("fill", MUTED),
        )
        .add(key)
}

pub fn battle_map(
    dungeon: &Dungeon,
    focus: Focus,
    audience: Audience,
    pixels_per_square: u32,
) -> Document {
    let view = View::battle(dungeon, focus, audience);
    let area = view.area;
    let room = &dungeon.map.rooms[focus.room];
    let mut title = format!("{}. {}", room.id, room.name);
    if let Some(phase) = focus.phase {
        title.push_str(&format!(
            " — Phase {}: {}",
            phase + 1,
            room.phases[phase].name
        ));
    }
    let (left, top) = (area.left() as f32, area.top() as f32);
    let footer = battle_footer(&view, left, area.bottom() as f32 + 0.9);
    let title_size =
        0.9f32.min((area.size.width as f32 + 0.5) / (title.chars().count() as f32 * 0.62));
    document(
        left - 1.0,
        top - 3.2,
        area.right() as f32 + 0.5,
        footer.1 + 0.2,
        pixels_per_square,
    )
    .add(map(&view, "#8f887a"))
    .add(frame(area))
    .add(coordinates(area))
    .add(text(&title, left, top - 1.9, title_size).set("font-weight", "bold"))
    .add(text(&scale(dungeon), left, top - 1.05, 0.45).set("fill", MUTED))
    .add(footer.0)
}

fn document(left: f32, top: f32, right: f32, bottom: f32, pixels_per_square: u32) -> Document {
    let (width, height) = (right - left, bottom - top);
    let pixels = pixels_per_square as f32;
    Document::new()
        .set("viewBox", (left, top, width, height))
        .set("width", width * pixels)
        .set("height", height * pixels)
        .add(
            Rectangle::new()
                .set("x", left)
                .set("y", top)
                .set("width", width)
                .set("height", height)
                .set("fill", PAPER),
        )
}

fn scale(dungeon: &Dungeon) -> String {
    format!(
        "1 square = {}",
        dungeon.map.scale.as_deref().unwrap_or("5 ft (1.5 m)")
    )
}

fn text(content: &str, x: f32, y: f32, size: f32) -> Text {
    Text::new(content)
        .set("x", x)
        .set("y", y)
        .set("font-size", size)
        .set("font-family", FONT)
        .set("fill", INK)
}

fn rectangle(rect: Rect) -> Rectangle {
    Rectangle::new()
        .set("x", rect.left())
        .set("y", rect.top())
        .set("width", rect.size.width)
        .set("height", rect.size.height)
}

fn frame(area: Rect) -> Rectangle {
    rectangle(area)
        .set("fill", "none")
        .set("stroke", INK)
        .set("stroke-width", 0.08)
}

fn centre(rect: Rect) -> (f32, f32) {
    (
        rect.left() as f32 + rect.size.width as f32 / 2.0,
        rect.top() as f32 + rect.size.height as f32 / 2.0,
    )
}

/// One path covering the squares, merged into runs along each row. The
/// squares must be sorted row by row, as `Point`'s ordering does.
fn squares_path<'p>(squares: impl IntoIterator<Item = &'p Point>) -> Data {
    let mut data = Data::new();
    let mut run: Option<(Point, i32)> = None;
    for square in squares {
        run = match run {
            Some((start, length)) if start.y == square.y && start.x + length == square.x => {
                Some((start, length + 1))
            }
            finished => {
                data = add_run(data, finished);
                Some((*square, 1))
            }
        };
    }
    add_run(data, run)
}

fn add_run(data: Data, run: Option<(Point, i32)>) -> Data {
    match run {
        Some((start, length)) => data
            .move_to((start.x, start.y))
            .horizontal_line_by(length)
            .vertical_line_by(1)
            .horizontal_line_by(-length)
            .close(),
        None => data,
    }
}

/// Wall edges merged into straight runs: (start corner, end corner).
fn wall_runs<'e>(edges: impl IntoIterator<Item = &'e Edge>) -> Vec<(Point, Point)> {
    let mut runs: Vec<(Point, Point, Orientation)> = Vec::new();
    let (mut horizontal, mut vertical): (Vec<Edge>, Vec<Edge>) = edges
        .into_iter()
        .copied()
        .partition(|edge| edge.orientation == Orientation::Horizontal);
    // Sort so that edges continuing a run come right after it.
    vertical.sort_by_key(|edge| (edge.start.x, edge.start.y));
    horizontal.sort_by_key(|edge| (edge.start.y, edge.start.x));
    for edge in horizontal.into_iter().chain(vertical) {
        let step = Edge::direction(edge.orientation);
        match runs.last_mut() {
            Some((_, end, orientation))
                if *orientation == edge.orientation && *end == edge.start =>
            {
                *end = edge.start + step
            }
            _ => runs.push((edge.start, edge.start + step, edge.orientation)),
        }
    }
    runs.into_iter()
        .map(|(start, end, _)| (start, end))
        .collect()
}

/// The dungeon itself: floor, terrain, grid, the edges of that terrain,
/// terrain drawn over the grid and its edges, walls, terrain captions,
/// objects, doors and tokens, clipped to the view's area. Terrain over the
/// grid hides what is beneath it, edges included. Terrain, its edges and its
/// captions go straight into their groups, so a map without the newer kinds
/// draws exactly what it did before they existed.
fn map(view: &View, grid_colour: &str) -> Group {
    let rock = Group::new()
        .add(definitions(view))
        .add(rectangle(view.area).set("fill", "url(#hatch)"));
    let on_floor = terrain(view, false)
        .into_iter()
        .chain([grid(view.area, grid_colour)])
        .chain(terrain_edges(view, false))
        .chain(terrain(view, true))
        .chain(terrain_edges(view, true))
        .fold(Group::new(), |group, path| group.add(path));
    let walled = surfaces(view)
        .into_iter()
        .fold(rock, |group, surface| group.add(surface))
        .add(on_floor.set("clip-path", "url(#floor)"))
        .add(walls(view));
    view.features
        .iter()
        .filter_map(terrain_caption)
        .fold(walled, |group, caption| group.add(caption))
        .add(
            view.features
                .iter()
                .filter(|feature| feature.kind.layer() == FeatureLayer::Object)
                .fold(Group::new(), |group, feature| group.add(object(feature))),
        )
        .add(view.doors.iter().fold(Group::new(), |group, door| {
            group.add(door_symbol(&door.placed))
        }))
        .add(
            view.tokens
                .iter()
                .fold(Group::new(), |group, token| group.add(token_disc(token))),
        )
        .set("clip-path", "url(#area)")
}

/// One filled path per surface the view has, floor first. They go straight
/// into the map group, so a map with only floor draws exactly one path.
fn surfaces(view: &View) -> Vec<Path> {
    squares_by_surface(view)
        .into_iter()
        .map(|(surface, squares)| {
            Path::new()
                .set("d", squares_path(&squares))
                .set("fill", surface_fill(surface))
        })
        .collect()
}

/// The view's open squares, grouped by surface, each group sorted row by row.
fn squares_by_surface(view: &View) -> BTreeMap<Surface, Vec<Point>> {
    let mut by_surface: BTreeMap<Surface, Vec<Point>> = BTreeMap::new();
    for square in view.floor.keys() {
        by_surface
            .entry(view.surface(*square))
            .or_default()
            .push(*square);
    }
    by_surface
}

/// The colour an open square of this surface is filled with.
pub(crate) fn surface_fill(surface: Surface) -> &'static str {
    match surface {
        Surface::Floor => FLOOR,
        Surface::Ground => GROUND,
    }
}

fn definitions(view: &View) -> Definitions {
    let hatch = Pattern::new()
        .set("id", "hatch")
        .set("patternUnits", "userSpaceOnUse")
        .set("width", 0.4)
        .set("height", 0.4)
        .set("patternTransform", "rotate(40)")
        .add(
            Rectangle::new()
                .set("width", 0.4)
                .set("height", 0.4)
                .set("fill", PAPER),
        )
        .add(
            Line::new()
                .set("x1", 0)
                .set("y1", 0)
                .set("x2", 0)
                .set("y2", 0.4)
                .set("stroke", HATCH)
                .set("stroke-width", 0.07),
        );
    let rubble = Pattern::new()
        .set("id", "rubble")
        .set("patternUnits", "userSpaceOnUse")
        .set("width", 0.5)
        .set("height", 0.5)
        .add(pebble(0.12, 0.15, 0.06))
        .add(pebble(0.37, 0.33, 0.08))
        .add(pebble(0.2, 0.42, 0.04));
    let patterns = Definitions::new().add(hatch).add(rubble);
    let shows_collapse = view
        .features
        .iter()
        .any(|feature| feature.kind == FeatureKind::Collapsed);
    let patterns = if shows_collapse {
        patterns.add(collapsed_pattern())
    } else {
        patterns
    };
    patterns
        .add(
            ClipPath::new()
                .set("id", "floor")
                .add(Path::new().set("d", squares_path(view.floor.keys()))),
        )
        .add(ClipPath::new().set("id", "area").add(rectangle(view.area)))
}

/// The dense cross-hatch over `collapsed` space. It is defined only on maps
/// that show some, so other maps stay as they were.
fn collapsed_pattern() -> Pattern {
    Pattern::new()
        .set("id", "collapsed")
        .set("patternUnits", "userSpaceOnUse")
        .set("width", 0.3)
        .set("height", 0.3)
        .set("patternTransform", "rotate(45)")
        .add(collapsed_line(0.0, 0.3))
        .add(collapsed_line(0.3, 0.0))
}

/// One line of the `collapsed` cross-hatch, from the pattern's corner.
fn collapsed_line(x2: f32, y2: f32) -> Line {
    Line::new()
        .set("x1", 0)
        .set("y1", 0)
        .set("x2", x2)
        .set("y2", y2)
        .set("stroke", "#4a443c")
        .set("stroke-width", 0.05)
}

fn pebble(x: f32, y: f32, radius: f32) -> Circle {
    Circle::new()
        .set("cx", x)
        .set("cy", y)
        .set("r", radius)
        .set("fill", "#7d7363")
}

/// The fill, then the pattern if any, of each terrain feature drawn under the
/// grid, or of each drawn over it.
fn terrain(view: &View, over_grid: bool) -> Vec<Path> {
    view.features
        .iter()
        .filter(|feature| feature.kind.layer() == FeatureLayer::Terrain)
        .filter(|feature| terrain_style(feature.kind).over_grid == over_grid)
        .flat_map(|feature| {
            let shape = Path::new().set("d", squares_path(&feature.shape.squares()));
            let style = terrain_style(feature.kind);
            let pattern = style
                .pattern
                .map(|pattern| shape.clone().set("fill", pattern));
            std::iter::once(shape.set("fill", style.fill)).chain(pattern)
        })
        .collect()
}

/// How a terrain kind is drawn.
struct TerrainStyle {
    fill: &'static str,
    /// Drawn over the fill.
    pattern: Option<&'static str>,
    edge: TerrainEdge,
    /// Drawn over the grid, hiding it: space nobody can stand in has no squares.
    over_grid: bool,
}

/// The line drawn around the outside of a terrain kind's squares, over the
/// grid. Most terrain has none: its fill is enough.
#[derive(Clone, Copy, PartialEq, Eq)]
enum TerrainEdge {
    None,
    /// A drop you can see across, like a `void`.
    Dashed,
    /// The face of space nobody enters, like `collapsed`.
    Solid,
}

/// The style most terrain has: a flat fill under the grid, with no pattern and
/// no edge. Each kind's style starts from it.
const PLAIN_TERRAIN: TerrainStyle = TerrainStyle {
    fill: "#dddddd",
    pattern: None,
    edge: TerrainEdge::None,
    over_grid: false,
};

fn terrain_style(kind: FeatureKind) -> TerrainStyle {
    match kind {
        FeatureKind::Water => TerrainStyle {
            fill: "#b9d9e6",
            ..PLAIN_TERRAIN
        },
        FeatureKind::Deep => TerrainStyle {
            fill: "#7fb0cc",
            ..PLAIN_TERRAIN
        },
        FeatureKind::Rubble => TerrainStyle {
            fill: "#e7e0d0",
            pattern: Some("url(#rubble)"),
            ..PLAIN_TERRAIN
        },
        FeatureKind::Pit => TerrainStyle {
            fill: "#2e2b28",
            ..PLAIN_TERRAIN
        },
        FeatureKind::Void => TerrainStyle {
            fill: "#cbd3d9",
            edge: TerrainEdge::Dashed,
            ..PLAIN_TERRAIN
        },
        FeatureKind::Collapsed => TerrainStyle {
            fill: "#a59b8a",
            pattern: Some("url(#collapsed)"),
            edge: TerrainEdge::Solid,
            over_grid: true,
        },
        FeatureKind::Lava => TerrainStyle {
            fill: "#e2763d",
            ..PLAIN_TERRAIN
        },
        FeatureKind::Mud => TerrainStyle {
            fill: "#b39672",
            ..PLAIN_TERRAIN
        },
        FeatureKind::Ice => TerrainStyle {
            fill: "#e3f1f6",
            ..PLAIN_TERRAIN
        },
        _ => PLAIN_TERRAIN,
    }
}

/// How a terrain edge's line is drawn.
struct EdgeStroke {
    width: f32,
    /// An SVG `stroke-dasharray`; `None` for a solid line.
    dashes: Option<&'static str>,
}

/// The line for a terrain edge, or `None` for no edge.
fn edge_stroke(edge: TerrainEdge) -> Option<EdgeStroke> {
    match edge {
        TerrainEdge::None => None,
        TerrainEdge::Dashed => Some(EdgeStroke {
            width: 0.06,
            dashes: Some("0.25 0.15"),
        }),
        TerrainEdge::Solid => Some(EdgeStroke {
            width: 0.08,
            dashes: None,
        }),
    }
}

/// One outline per terrain kind that has an edge and is on the map, around
/// all of that kind's squares together, so touching areas share one outline:
/// for the kinds drawn under the grid, or for those drawn over it.
fn terrain_edges(view: &View, over_grid: bool) -> Vec<Path> {
    FeatureKind::iter()
        .filter(|kind| terrain_style(*kind).over_grid == over_grid)
        .filter_map(|kind| {
            let stroke = edge_stroke(terrain_style(kind).edge)?;
            let squares: BTreeSet<Point> = view
                .features
                .iter()
                .filter(|feature| feature.kind == kind)
                .flat_map(|feature| feature.shape.squares())
                .collect();
            (!squares.is_empty()).then(|| edge_path(&outline(&squares), &stroke))
        })
        .collect()
}

/// The edges between the squares and the squares around them.
fn outline(squares: &BTreeSet<Point>) -> Vec<Edge> {
    squares
        .iter()
        .flat_map(|square| {
            square
                .neighbours()
                .into_iter()
                .filter(|neighbour| !squares.contains(neighbour))
                .map(|neighbour| Edge::between(*square, neighbour))
        })
        .collect()
}

fn edge_path(edges: &[Edge], stroke: &EdgeStroke) -> Path {
    let data = wall_runs(edges)
        .into_iter()
        .fold(Data::new(), |data, (start, end)| {
            data.move_to((start.x, start.y)).line_to((end.x, end.y))
        });
    let path = Path::new()
        .set("d", data)
        .set("stroke", INK)
        .set("stroke-width", stroke.width)
        .set("fill", "none");
    match stroke.dashes {
        Some(dashes) => path.set("stroke-dasharray", dashes),
        None => path,
    }
}

/// A terrain feature's label, written centred on its `terrain_caption_row`.
/// Players never see one: the view strips labels other than `text` from
/// their maps.
fn terrain_caption(feature: &Feature) -> Option<Text> {
    let row = terrain_caption_row(feature)?;
    let label = feature.label.as_deref()?;
    let (cx, _) = centre(row);
    Some(
        halo(text(label, cx, row.bottom() as f32 - 0.35, 0.38))
            .set("text-anchor", "middle")
            .set("font-style", "italic"),
    )
}

fn grid(area: Rect, colour: &str) -> Path {
    let columns = (area.left()..=area.right()).fold(Data::new(), |data, x| {
        data.move_to((x, area.top()))
            .vertical_line_to(area.bottom())
    });
    let lines = (area.top()..=area.bottom()).fold(columns, |data, y| {
        data.move_to((area.left(), y))
            .horizontal_line_to(area.right())
    });
    Path::new()
        .set("d", lines)
        .set("stroke", colour)
        .set("stroke-width", 0.035)
        .set("fill", "none")
}

fn walls(view: &View) -> Path {
    let data = wall_runs(&view.walls)
        .into_iter()
        .fold(Data::new(), |data, (start, end)| {
            data.move_to((start.x, start.y)).line_to((end.x, end.y))
        });
    Path::new()
        .set("d", data)
        .set("stroke", INK)
        .set("stroke-width", WALL_WIDTH)
        .set("stroke-linecap", "square")
        .set("fill", "none")
}

fn object(feature: &Feature) -> Group {
    let Some(bounds) = feature.shape.bounds() else {
        return Group::new();
    };
    let (cx, cy) = centre(bounds);
    let small = bounds.size.width.min(bounds.size.height) as f32;
    let drawing = match feature.kind {
        FeatureKind::Pillar => Group::new().add(disc(cx, cy, 0.38 * small, INK)),
        FeatureKind::Statue => Group::new()
            .add(disc(cx, cy, 0.4 * small, "#d9d4c7"))
            .add(disc(cx, cy, 0.18 * small, "#a9a293")),
        FeatureKind::Altar => Group::new().add(inset_box(bounds, 0.12, "#e4dccb")),
        FeatureKind::Table => Group::new().add(inset_box(bounds, 0.1, "#caa47a")),
        FeatureKind::Throne => Group::new()
            .add(inset_box(bounds, 0.15, "#c49a3a"))
            .add(inset_box(bounds, 0.15, INK).set("height", 0.15)),
        FeatureKind::Bed => Group::new()
            .add(inset_box(bounds, 0.1, "#ece7da"))
            .add(inset_box(bounds, 0.2, "#ffffff").set("height", 0.25)),
        FeatureKind::Chest => {
            Group::new().add(centred_box(cx, cy, 0.6 * small, 0.42 * small, "#a5733d"))
        }
        FeatureKind::Crate => Group::new().add(inset_box(bounds, 0.18, "#b98d58")),
        FeatureKind::Barrel => Group::new().add(disc(cx, cy, 0.32 * small, "#a87a48")),
        FeatureKind::Brazier => Group::new()
            .add(disc(cx, cy, 0.3 * small, "#3b3530"))
            .add(disc(cx, cy, 0.17 * small, "#f0a030")),
        FeatureKind::Well | FeatureKind::Fountain => Group::new()
            .add(disc(cx, cy, 0.42 * small, "#cfc8b8"))
            .add(disc(cx, cy, 0.28 * small, "#7fb0cc")),
        FeatureKind::Trap => trap_cross(bounds),
        FeatureKind::Stairs => stairs(feature, bounds),
        FeatureKind::Text => Group::new(),
        FeatureKind::Water
        | FeatureKind::Deep
        | FeatureKind::Rubble
        | FeatureKind::Pit
        | FeatureKind::Void
        | FeatureKind::Collapsed
        | FeatureKind::Lava
        | FeatureKind::Mud
        | FeatureKind::Ice => Group::new(),
    };
    let caption = match (&feature.label, feature.kind) {
        (Some(label), FeatureKind::Text) => Some(halo(text(label, cx, cy + 0.2, 0.55))),
        (Some(label), _) => Some(halo(text(label, cx, bounds.bottom() as f32 + 0.38, 0.38))),
        _ => None,
    };
    caption.into_iter().fold(drawing, |group, caption| {
        group.add(
            caption
                .set("text-anchor", "middle")
                .set("font-style", "italic"),
        )
    })
}

/// Text with a floor-coloured outline, readable over lines.
fn halo(text: Text) -> Text {
    text.set("stroke", FLOOR)
        .set("stroke-width", 0.12)
        .set("paint-order", "stroke")
}

fn disc(cx: f32, cy: f32, radius: f32, fill: &str) -> Circle {
    Circle::new()
        .set("cx", cx)
        .set("cy", cy)
        .set("r", radius)
        .set("fill", fill)
        .set("stroke", INK)
        .set("stroke-width", 0.05)
}

fn inset_box(bounds: Rect, inset: f32, fill: &str) -> Rectangle {
    Rectangle::new()
        .set("x", bounds.left() as f32 + inset)
        .set("y", bounds.top() as f32 + inset)
        .set("width", bounds.size.width as f32 - 2.0 * inset)
        .set("height", bounds.size.height as f32 - 2.0 * inset)
        .set("fill", fill)
        .set("stroke", INK)
        .set("stroke-width", 0.05)
}

fn centred_box(cx: f32, cy: f32, width: f32, height: f32, fill: &str) -> Rectangle {
    Rectangle::new()
        .set("x", cx - width / 2.0)
        .set("y", cy - height / 2.0)
        .set("width", width)
        .set("height", height)
        .set("fill", fill)
        .set("stroke", INK)
        .set("stroke-width", 0.05)
}

fn trap_cross(bounds: Rect) -> Group {
    let (left, top) = (bounds.left() as f32 + 0.22, bounds.top() as f32 + 0.22);
    let (right, bottom) = (bounds.right() as f32 - 0.22, bounds.bottom() as f32 - 0.22);
    let cross = Data::new()
        .move_to((left, top))
        .line_to((right, bottom))
        .move_to((right, top))
        .line_to((left, bottom));
    Group::new().add(
        Path::new()
            .set("d", cross)
            .set("stroke", "#b8322a")
            .set("stroke-width", 0.09)
            .set("stroke-linecap", "round"),
    )
}

/// Steps across the way you walk, an arrow pointing that way, and "up" or "down".
fn stairs(feature: &Feature, bounds: Rect) -> Group {
    let toward = feature
        .stairs
        .toward
        .unwrap_or(if bounds.size.width >= bounds.size.height {
            Side::East
        } else {
            Side::South
        });
    let across_x = matches!(toward, Side::East | Side::West);
    let length = if across_x {
        bounds.size.width
    } else {
        bounds.size.height
    };
    let steps = (length * 3).max(2);
    let step_lines = (1..steps).fold(Data::new(), |data, step| {
        let fraction = step as f32 / steps as f32;
        if across_x {
            let x = bounds.left() as f32 + fraction * bounds.size.width as f32;
            data.move_to((x, bounds.top() as f32))
                .vertical_line_to(bounds.bottom() as f32)
        } else {
            let y = bounds.top() as f32 + fraction * bounds.size.height as f32;
            data.move_to((bounds.left() as f32, y))
                .horizontal_line_to(bounds.right() as f32)
        }
    });
    let (cx, cy) = centre(bounds);
    let (dx, dy) = match toward {
        Side::East => (1.0, 0.0),
        Side::West => (-1.0, 0.0),
        Side::North => (0.0, -1.0),
        Side::South => (0.0, 1.0),
    };
    let (tip_x, tip_y) = (cx + dx * 0.3, cy + dy * 0.3);
    let arrow = Data::new()
        .move_to((cx - dx * 0.3, cy - dy * 0.3))
        .line_to((tip_x, tip_y))
        .move_to((tip_x - dx * 0.15 - dy * 0.15, tip_y - dy * 0.15 - dx * 0.15))
        .line_to((tip_x, tip_y))
        .line_to((tip_x - dx * 0.15 + dy * 0.15, tip_y - dy * 0.15 + dx * 0.15));
    let word = if feature.stairs.down { "down" } else { "up" };
    let word_y = if across_x {
        bounds.bottom() as f32 - 0.12
    } else {
        cy + 0.1
    };
    Group::new()
        .add(
            rectangle(bounds)
                .set("fill", FLOOR)
                .set("stroke", INK)
                .set("stroke-width", 0.05),
        )
        .add(
            Path::new()
                .set("d", step_lines)
                .set("stroke", INK)
                .set("stroke-width", 0.04),
        )
        .add(
            Path::new()
                .set("d", arrow)
                .set("stroke", INK)
                .set("stroke-width", 0.07)
                .set("fill", "none")
                .set("stroke-linecap", "round"),
        )
        .add(text(word, cx, word_y, 0.3).set("text-anchor", "middle"))
}

/// A door drawn on its grid line. Openings (arches) are just the gap in the wall.
fn door_symbol(door: &PlacedDoor) -> Group {
    let frame = DoorFrame::of(door);
    let length = door.width as f32;
    let (mid_x, mid_y) = frame.at(length / 2.0, 0.0);
    match door.kind {
        DoorKind::Arch => Group::new(),
        DoorKind::Door => Group::new().add(frame.leaf(0.1, length - 0.1)),
        DoorKind::Locked => Group::new().add(frame.leaf(0.1, length - 0.1)).add(
            Circle::new()
                .set("cx", mid_x)
                .set("cy", mid_y)
                .set("r", 0.1)
                .set("fill", INK),
        ),
        DoorKind::Double => Group::new()
            .add(frame.leaf(0.1, length / 2.0))
            .add(frame.leaf(length / 2.0, length - 0.1)),
        DoorKind::Portcullis => {
            let bars = door.width * 4;
            (0..=bars).fold(Group::new(), |group, bar| {
                let (x, y) = frame.at(0.1 + (length - 0.2) * bar as f32 / bars as f32, 0.0);
                group.add(
                    Circle::new()
                        .set("cx", x)
                        .set("cy", y)
                        .set("r", 0.07)
                        .set("fill", INK),
                )
            })
        }
        DoorKind::Secret => Group::new().add(
            halo(text("S", mid_x, mid_y + 0.19, 0.55))
                .set("text-anchor", "middle")
                .set("font-weight", "bold")
                .set("fill", "#b8322a"),
        ),
    }
}

/// Coordinates relative to a door: distance along its grid line, and offset across it.
struct DoorFrame {
    start: Point,
    along: Point,
    across: Point,
}

impl DoorFrame {
    fn of(door: &PlacedDoor) -> Self {
        let along = Edge::direction(door.orientation);
        DoorFrame {
            start: door.start,
            along,
            across: Point::new(along.y, along.x),
        }
    }

    fn at(&self, distance: f32, offset: f32) -> (f32, f32) {
        let x =
            self.start.x as f32 + self.along.x as f32 * distance + self.across.x as f32 * offset;
        let y =
            self.start.y as f32 + self.along.y as f32 * distance + self.across.y as f32 * offset;
        (x, y)
    }

    /// A door leaf from `from` to `to` along the line.
    fn leaf(&self, from: f32, to: f32) -> Rectangle {
        let ((x0, y0), (x1, y1)) = (self.at(from, -0.13), self.at(to, 0.13));
        Rectangle::new()
            .set("x", x0.min(x1))
            .set("y", y0.min(y1))
            .set("width", (x1 - x0).abs())
            .set("height", (y1 - y0).abs())
            .set("fill", FLOOR)
            .set("stroke", INK)
            .set("stroke-width", 0.06)
    }
}

fn token_disc(token: &Token) -> Group {
    let radius = token.size as f32 / 2.0;
    let (cx, cy) = (token.at.x as f32 + radius, token.at.y as f32 + radius);
    let fill = match token.allegiance {
        Allegiance::Enemy => "#b8322a",
        Allegiance::Ally => "#2f6db5",
        Allegiance::Npc => "#3c8a4e",
        Allegiance::Neutral => "#7a7368",
    };
    let font_size = token.size as f32
        * match token.id.chars().count() {
            0..=2 => 0.42,
            3 => 0.34,
            _ => 0.26,
        };
    Group::new()
        .add(
            Circle::new()
                .set("cx", cx)
                .set("cy", cy)
                .set("r", radius - 0.08)
                .set("fill", fill)
                .set("stroke", "#ffffff")
                .set("stroke-width", 0.07),
        )
        .add(
            text(&token.id, cx, cy + font_size * 0.35, font_size)
                .set("text-anchor", "middle")
                .set("font-weight", "bold")
                .set("fill", "#ffffff"),
        )
}

fn room_numbers(view: &View) -> Group {
    view.room_labels.iter().fold(Group::new(), |group, label| {
        let (x, y) = (label.square.x as f32 + 0.5, label.square.y as f32 + 0.5);
        let radius = 0.5 + 0.12 * label.id.chars().count().saturating_sub(1) as f32;
        group
            .add(
                Circle::new()
                    .set("cx", x)
                    .set("cy", y)
                    .set("r", radius)
                    .set("fill", FLOOR)
                    .set("stroke", INK)
                    .set("stroke-width", 0.08),
            )
            .add(
                text(&label.id, x, y + 0.2, 0.58)
                    .set("text-anchor", "middle")
                    .set("font-weight", "bold"),
            )
    })
}

const KEY_WIDTH: f32 = 18.0;
/// How many characters of a note fit on one line of the key.
const KEY_CHARACTERS_PER_LINE: usize = (KEY_WIDTH / (0.48 * 0.5)) as usize;

/// The room key beside the overview, and the y coordinate below its last line:
/// the map's notes, the rooms in play, then closed rooms under their own
/// heading.
fn room_key(dungeon: &Dungeon, left: f32, top: f32) -> (Group, f32) {
    let mut lines = vec![text("Key", left, top, 0.75).set("font-weight", "bold")];
    let mut y = top + 1.0;
    for note in &dungeon.map.notes {
        for line in wrap(note, KEY_CHARACTERS_PER_LINE) {
            lines.push(text(&line, left, y, 0.48).set("font-style", "italic"));
            y += 0.65;
        }
        y += 0.3;
    }
    let (closed, open): (Vec<_>, Vec<_>) =
        (0..dungeon.rooms.len()).partition(|room| dungeon.rooms[*room].closed);
    for room in open {
        let battle_map = battle_map_line(dungeon, room);
        y = room_entry(
            &mut lines,
            &dungeon.map.rooms[room],
            battle_map,
            INK,
            left,
            y,
        );
    }
    if !closed.is_empty() {
        lines.push(
            text("Closed", left, y, 0.58)
                .set("font-weight", "bold")
                .set("fill", MUTED),
        );
        y += 0.75;
    }
    for room in closed {
        let battle_map = battle_map_line(dungeon, room);
        y = room_entry(
            &mut lines,
            &dungeon.map.rooms[room],
            battle_map,
            MUTED,
            left,
            y,
        );
    }
    let group = lines
        .into_iter()
        .fold(Group::new(), |group, line| group.add(line));
    (group, y)
}

/// The key's line saying how many battle maps the room at this index has, or
/// `None` if it has none (closed rooms never do).
fn battle_map_line(dungeon: &Dungeon, room: usize) -> Option<String> {
    if !dungeon.has_battle_map(room) {
        return None;
    }
    Some(match dungeon.map.rooms[room].phases.len() {
        0 => "Battle map".to_string(),
        1 => "Battle map, 1 phase".to_string(),
        phases => format!("Battle map, {phases} phases"),
    })
}

/// Adds one room's lines to the key, starting at `top`: its number and name in
/// `colour`, its notes, and its `battle_map` line if any. Returns the y below
/// them.
fn room_entry(
    lines: &mut Vec<Text>,
    room: &Room,
    battle_map: Option<String>,
    colour: &str,
    left: f32,
    top: f32,
) -> f32 {
    let mut y = top;
    lines.push(
        text(&format!("{}. {}", room.id, room.name), left, y, 0.58)
            .set("font-weight", "bold")
            .set("fill", colour),
    );
    y += 0.75;
    for line in room
        .contents
        .notes
        .iter()
        .flat_map(|note| wrap(note, KEY_CHARACTERS_PER_LINE))
    {
        lines.push(text(&line, left + 0.4, y, 0.48).set("fill", colour));
        y += 0.62;
    }
    if let Some(summary) = battle_map {
        lines.push(
            text(&summary, left + 0.4, y, 0.42)
                .set("font-style", "italic")
                .set("fill", MUTED),
        );
        y += 0.6;
    }
    y + 0.35
}

/// Column letters above the map and row numbers to its left.
fn coordinates(area: Rect) -> Group {
    let columns = (0..area.size.width).fold(Group::new(), |group, column| {
        let x = area.left() as f32 + column as f32 + 0.5;
        group.add(
            text(
                &column_name(column as usize),
                x,
                area.top() as f32 - 0.25,
                0.4,
            )
            .set("text-anchor", "middle")
            .set("fill", MUTED),
        )
    });
    (0..area.size.height).fold(columns, |group, row| {
        let y = area.top() as f32 + row as f32 + 0.65;
        group.add(
            text(&(row + 1).to_string(), area.left() as f32 - 0.15, y, 0.4)
                .set("text-anchor", "end")
                .set("fill", MUTED),
        )
    })
}

/// The token legend, and the phase's notes for GMs. Returns the y below it.
fn battle_footer(view: &View, left: f32, top: f32) -> (Group, f32) {
    let characters_per_line = (view.area.size.width as f32 / 0.25) as usize;
    let legend: Vec<String> = view
        .tokens
        .iter()
        .map(|token| match &token.name {
            Some(name) => format!("{} {}", token.id, name),
            None => token.id.clone(),
        })
        .collect();
    let legend_lines = if legend.is_empty() {
        Vec::new()
    } else {
        wrap(&legend.join("  ·  "), characters_per_line)
    };
    let note_lines = view
        .phase_notes
        .iter()
        .flat_map(|note| wrap(note, characters_per_line));
    let mut y = top;
    let mut group = Group::new();
    for line in legend_lines {
        group = group.add(text(&line, left, y, 0.45));
        y += 0.7;
    }
    for line in note_lines {
        group = group.add(text(&line, left, y, 0.45).set("font-style", "italic"));
        y += 0.7;
    }
    (group, y)
}

/// A, B, ... Z, AA, AB, ...
fn column_name(index: usize) -> String {
    let letter = (b'A' + (index % 26) as u8) as char;
    match index / 26 {
        0 => letter.to_string(),
        more => format!("{}{letter}", column_name(more - 1)),
    }
}

fn wrap(paragraph: &str, width: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in paragraph.split_whitespace() {
        match lines.last_mut() {
            Some(line) if line.len() + 1 + word.len() <= width => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_string()),
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn column_names() {
        assert_eq!(column_name(0), "A");
        assert_eq!(column_name(25), "Z");
        assert_eq!(column_name(26), "AA");
        assert_eq!(column_name(27), "AB");
    }

    #[test]
    fn wraps_words() {
        assert_eq!(wrap("aa bb cc", 5), ["aa bb", "cc"]);
    }

    #[test]
    fn merges_squares_and_walls_into_runs() {
        let squares = [
            Point::new(0, 0),
            Point::new(1, 0),
            Point::new(3, 0),
            Point::new(0, 1),
        ];
        assert_eq!(squares_path(&squares).len(), 3 * 5);
        let edges = [0, 1, 2].map(|x| Edge {
            start: Point::new(x, 0),
            orientation: Orientation::Horizontal,
        });
        assert_eq!(wall_runs(&edges), [(Point::new(0, 0), Point::new(3, 0))]);
    }

    #[test]
    fn outline_goes_around_the_squares() {
        let squares = BTreeSet::from([Point::new(0, 0), Point::new(1, 0)]);
        let runs = wall_runs(&outline(&squares));
        let expected = [
            (Point::new(0, 0), Point::new(2, 0)),
            (Point::new(0, 1), Point::new(2, 1)),
            (Point::new(0, 0), Point::new(0, 1)),
            (Point::new(2, 0), Point::new(2, 1)),
        ];
        assert_eq!(runs, expected);
    }

    /// A caption on `all` terrain in a `cells` room sits in the lowest row
    /// that has squares, not in the rock rows below it.
    #[test]
    fn caption_on_all_terrain_sits_in_the_last_row_with_squares() {
        let source = "room 1 \"Pit\" cells 0,0 battle\n  |#....#\n  |#....#\n  |######\n  void all \"drop\"\n";
        let dungeon = crate::layout::lay_out(mapmaker_format::parse(source).unwrap()).unwrap();
        let focus = Focus {
            room: 0,
            phase: None,
        };
        let view = View::battle(&dungeon, focus, Audience::Gm);
        let void = view
            .features
            .iter()
            .find(|feature| feature.kind == FeatureKind::Void)
            .unwrap();
        let caption = terrain_caption(void).unwrap().to_string();
        assert!(caption.contains("y=\"1.65\""), "{caption}");
    }

    #[test]
    fn collapse_hides_the_edges_of_terrain_beneath_it() {
        let source = "room 1 \"R\" 0,0 6x6\n  void 0,0 3x4\n  collapsed 2,0 2x4\n";
        let dungeon = crate::layout::lay_out(mapmaker_format::parse(source).unwrap()).unwrap();
        let svg = overview(&dungeon, 40).to_string();
        let void_edge = svg.find("stroke-dasharray").expect("void edge drawn");
        let collapse_fill = svg.find("#a59b8a").expect("collapse drawn");
        assert!(
            void_edge < collapse_fill,
            "the void's dashed edge is drawn over the collapse:\n{svg}"
        );
    }
}
