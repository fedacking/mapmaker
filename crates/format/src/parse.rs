//! Parsing stage 2: each line of the tree to the model. There is one function
//! per place a line can be (top level, room, phase), each a `match` on the
//! line's first word; anything not matched there isn't allowed there.

use std::str::FromStr;

use strum::{IntoEnumIterator, VariantNames};

use crate::Diagnostic;
use crate::grid::{Point, Radius, Rect, Size};
use crate::model::*;
use crate::tree::{self, Line, Word};
use crate::vocab::*;

pub fn parse(source: &str) -> Result<Map, Vec<Diagnostic>> {
    let lines = tree::build(source)?;
    let mut diagnostics = Vec::new();
    let mut map = Map::default();
    for line in &lines {
        if let Err(diagnostic) = top_level(&mut map, line, &mut diagnostics) {
            diagnostics.push(diagnostic);
        }
    }
    if diagnostics.is_empty() {
        Ok(map)
    } else {
        Err(diagnostics)
    }
}

/// The first word of a line.
enum Head {
    Keyword(Keyword),
    Feature(FeatureKind),
}

fn head(line: &Line) -> Result<Head, Diagnostic> {
    let word = match &line.words[0] {
        Word::Bare(word) => word.as_str(),
        Word::Quoted(text) => {
            return Err(Diagnostic::new(
                line.number,
                format!("a line can't start with text (\"{text}\")"),
            ));
        }
    };
    if let Ok(keyword) = word.parse() {
        return Ok(Head::Keyword(keyword));
    }
    word.parse().map(Head::Feature).map_err(|_| {
        let known: Vec<&str> = Keyword::VARIANTS
            .iter()
            .chain(FeatureKind::VARIANTS)
            .copied()
            .collect();
        Diagnostic::new(
            line.number,
            format!(
                "unknown keyword `{word}`; expected one of: {}",
                known.join(", ")
            ),
        )
    })
}

fn misplaced(line: &Line, keyword: Keyword) -> Diagnostic {
    let places: Vec<&str> = keyword
        .places()
        .iter()
        .map(|place| place.as_ref())
        .collect();
    Diagnostic::new(
        line.number,
        format!(
            "`{}` can't go here; it belongs at: {}",
            keyword.as_ref(),
            places.join(", ")
        ),
    )
}

fn top_level(
    map: &mut Map,
    line: &Line,
    diagnostics: &mut Vec<Diagnostic>,
) -> Result<(), Diagnostic> {
    let mut args = Args::new(line);
    match head(line)? {
        Head::Keyword(Keyword::Room) => {
            map.rooms.push(room(line, &mut args, diagnostics)?);
            return Ok(());
        }
        Head::Keyword(Keyword::Map) => map.title = Some(args.text("the title")?),
        Head::Keyword(Keyword::Scale) => map.scale = Some(args.text("the scale")?),
        Head::Keyword(Keyword::Note) => map.notes.push(args.text("the note")?),
        Head::Keyword(Keyword::Corridor) => map.corridors.push(corridor(&mut args)?),
        Head::Keyword(Keyword::Door) => map.doors.push(door(&mut args)?),
        Head::Keyword(Keyword::Outside) => map.outside.push(outside(&mut args)?),
        Head::Keyword(Keyword::Wall) => map.contents.walls.push(wall(&mut args)?),
        Head::Feature(kind) => map
            .contents
            .features
            .push(feature(kind, &mut args, Place::Top)?),
        Head::Keyword(other) => return Err(misplaced(line, other)),
    }
    args.finish()?;
    no_children(line)
}

fn outside(args: &mut Args) -> Result<Outside, Diagnostic> {
    let shape = shape(args, ShapeUse::Outside)?;
    Ok(Outside {
        shape,
        line: args.line,
    })
}

fn room(
    line: &Line,
    args: &mut Args,
    diagnostics: &mut Vec<Diagnostic>,
) -> Result<Room, Diagnostic> {
    let id = args.bare("the room id")?;
    if id.contains(['.', '@', ',']) {
        return Err(args.error(format!("room id `{id}` may not contain `.`, `@` or `,`")));
    }
    let name = args.text("the room name")?;
    let mut shape = shape(args, ShapeUse::Room)?;
    let options = args.options::<RoomFlag>(&[Setting::Margin])?;
    args.finish()?;
    if let Shape::Cells { rows, .. } = &mut shape {
        *rows = cell_rows(line)?;
    } else if !line.rows.is_empty() {
        return Err(Diagnostic::new(
            line.number,
            "`|` rows need the room shape `cells X,Y`",
        ));
    }
    let mut room = Room {
        id,
        name,
        shape,
        labels: Vec::new(),
        battle: options.flags.contains(&RoomFlag::Battle),
        outdoors: options.flags.contains(&RoomFlag::Outdoors),
        margin: options.setting(Setting::Margin).unwrap_or(2),
        contents: Contents::default(),
        phases: Vec::new(),
        doors: Vec::new(),
        line: line.number,
    };
    for child in &line.children {
        if let Err(diagnostic) = room_line(&mut room, child) {
            diagnostics.push(diagnostic);
        }
    }
    Ok(room)
}

fn room_line(room: &mut Room, line: &Line) -> Result<(), Diagnostic> {
    let mut args = Args::new(line);
    match head(line)? {
        Head::Keyword(Keyword::Phase) => {
            room.phases.push(phase(line, &mut args)?);
            return Ok(());
        }
        Head::Keyword(Keyword::Label) => room.labels.push(Label {
            at: args.value("the label square")?,
            line: line.number,
        }),
        Head::Keyword(Keyword::Door) => room.doors.push(door(&mut args)?),
        Head::Keyword(Keyword::Note) => room.contents.notes.push(args.text("the note")?),
        Head::Keyword(Keyword::Wall) => room.contents.walls.push(wall(&mut args)?),
        Head::Keyword(Keyword::Token) => room.contents.tokens.push(token(&mut args)?),
        Head::Feature(kind) => room
            .contents
            .features
            .push(feature(kind, &mut args, Place::Room)?),
        Head::Keyword(other) => return Err(misplaced(line, other)),
    }
    args.finish()?;
    no_children(line)
}

fn phase(line: &Line, args: &mut Args) -> Result<Phase, Diagnostic> {
    let name = args.text("the phase name")?;
    args.finish()?;
    let mut contents = Contents::default();
    for child in &line.children {
        phase_line(&mut contents, child)?;
    }
    Ok(Phase {
        name,
        contents,
        line: line.number,
    })
}

fn phase_line(contents: &mut Contents, line: &Line) -> Result<(), Diagnostic> {
    let mut args = Args::new(line);
    match head(line)? {
        Head::Keyword(Keyword::Note) => contents.notes.push(args.text("the note")?),
        Head::Keyword(Keyword::Wall) => contents.walls.push(wall(&mut args)?),
        Head::Keyword(Keyword::Token) => contents.tokens.push(token(&mut args)?),
        Head::Feature(kind) => contents
            .features
            .push(feature(kind, &mut args, Place::Phase)?),
        Head::Keyword(other) => return Err(misplaced(line, other)),
    }
    args.finish()?;
    no_children(line)
}

fn no_children(line: &Line) -> Result<(), Diagnostic> {
    match (line.children.first(), line.rows.is_empty()) {
        (Some(child), _) => Err(Diagnostic::new(
            child.number,
            "only `room` and `phase` lines can have lines indented under them",
        )),
        (None, false) => Err(Diagnostic::new(
            line.number,
            "`|` rows belong under a `room ... cells X,Y` line",
        )),
        (None, true) => Ok(()),
    }
}

fn cell_rows(line: &Line) -> Result<Vec<Vec<CellChar>>, Diagnostic> {
    if line.rows.is_empty() {
        return Err(Diagnostic::new(
            line.number,
            "a `cells` room needs `|` rows indented under it",
        ));
    }
    line.rows
        .iter()
        .map(|text| cell_row(line.number, text))
        .collect()
}

fn cell_row(line: usize, text: &str) -> Result<Vec<CellChar>, Diagnostic> {
    text.chars()
        .map(|char| {
            char.to_string().parse().map_err(|_| {
                Diagnostic::new(
                    line,
                    format!(
                        "unknown cell `{char}`; use one of: {}",
                        CellChar::VARIANTS.join(" ")
                    ),
                )
            })
        })
        .collect()
}

/// What a line uses its shape for. Each use takes only some shape keywords;
/// `refusal` is the one rule for which, and both the list `shape` offers when
/// a line has no shape and the errors for keywords a use turns down come
/// from it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ShapeUse {
    /// An `outside` area.
    Outside,
    /// A room's floor.
    Room,
    /// A feature of this layer, at this place.
    Feature { layer: FeatureLayer, place: Place },
}

impl ShapeUse {
    /// Why this use turns down `keyword`; `None` if it takes it.
    fn refusal(self, keyword: ShapeKeyword) -> Option<&'static str> {
        match (keyword, self) {
            (ShapeKeyword::Circle | ShapeKeyword::Poly, _) => None,
            (ShapeKeyword::Cells, ShapeUse::Room) => None,
            (ShapeKeyword::Cells, _) => Some("`cells` is only for rooms"),
            (ShapeKeyword::All, ShapeUse::Room) => {
                Some("`all` is for terrain inside a room, not a room's shape")
            }
            (ShapeKeyword::All, ShapeUse::Outside)
            | (
                ShapeKeyword::All,
                ShapeUse::Feature {
                    place: Place::Top, ..
                },
            ) => Some("`all` means the whole room, so it only works inside a room"),
            (
                ShapeKeyword::All,
                ShapeUse::Feature {
                    layer: FeatureLayer::Terrain,
                    ..
                },
            ) => None,
            (ShapeKeyword::All, ShapeUse::Feature { .. }) => Some("`all` is for terrain only"),
        }
    }

    /// The shape keywords this use takes.
    fn keywords(self) -> impl Iterator<Item = ShapeKeyword> {
        ShapeKeyword::iter().filter(move |keyword| self.refusal(*keyword).is_none())
    }
}

fn shape(args: &mut Args, shape_use: ShapeUse) -> Result<Shape, Diagnostic> {
    let keyword = args.optional::<ShapeKeyword>();
    if let Some(refusal) = keyword.and_then(|keyword| shape_use.refusal(keyword)) {
        return Err(args.error(refusal));
    }
    match keyword {
        Some(ShapeKeyword::Circle) => {
            let center = args.value("the circle's centre")?;
            let Radius(radius) = args.value("the radius")?;
            Ok(Shape::Circle { center, radius })
        }
        Some(ShapeKeyword::Poly) => {
            let corners: Vec<Point> = std::iter::from_fn(|| args.optional()).collect();
            if corners.len() < 3 {
                return Err(args.error("`poly` needs at least three corners"));
            }
            Ok(Shape::Polygon(corners))
        }
        Some(ShapeKeyword::Cells) => Ok(Shape::Cells {
            origin: args.value("the first row's square")?,
            rows: Vec::new(),
        }),
        Some(ShapeKeyword::All) => Ok(Shape::WholeRoom),
        None => {
            let origin = args.value(&shape_choices(shape_use))?;
            let size = args.optional().unwrap_or(Size {
                width: 1,
                height: 1,
            });
            Ok(Shape::Rect(Rect::new(origin, size)))
        }
    }
}

/// What `shape` asks for when a line has none: the plain forms, then the
/// shape keywords this use takes.
fn shape_choices(shape_use: ShapeUse) -> String {
    let keywords: Vec<String> = shape_use
        .keywords()
        .map(|keyword| format!("`{}`", keyword.as_ref()))
        .collect();
    format!("a shape (`X,Y`, `X,Y WxH`, {})", keywords.join(", "))
}

fn feature(kind: FeatureKind, args: &mut Args, place: Place) -> Result<Feature, Diagnostic> {
    let layer = kind.layer();
    let shape = shape(args, ShapeUse::Feature { layer, place })?;
    let label = args.optional_text();
    if kind == FeatureKind::Text && label.is_none() {
        return Err(args.error("`text` needs a \"LABEL\""));
    }
    let flags = args.options::<FeatureFlag>(&[])?.flags;
    let toward = flags.iter().find_map(|flag| match flag {
        FeatureFlag::North => Some(Side::North),
        FeatureFlag::South => Some(Side::South),
        FeatureFlag::East => Some(Side::East),
        FeatureFlag::West => Some(Side::West),
        _ => None,
    });
    let down = flags.contains(&FeatureFlag::Down);
    if kind != FeatureKind::Stairs && (down || toward.is_some() || flags.contains(&FeatureFlag::Up))
    {
        return Err(args.error("`up`, `down` and directions are only for stairs"));
    }
    Ok(Feature {
        kind,
        shape,
        label,
        hidden: kind == FeatureKind::Trap || flags.contains(&FeatureFlag::Hidden),
        stairs: Stairs { down, toward },
        line: args.line,
    })
}

fn token(args: &mut Args) -> Result<Token, Diagnostic> {
    let id = args.bare("the token id")?;
    let at = args.value("the token's square")?;
    let name = args.optional_text();
    let flags = args.options::<TokenFlag>(&[])?.flags;
    let allegiance = flags
        .iter()
        .find_map(|flag| match flag {
            TokenFlag::Enemy => Some(Allegiance::Enemy),
            TokenFlag::Ally => Some(Allegiance::Ally),
            TokenFlag::Npc => Some(Allegiance::Npc),
            TokenFlag::Neutral => Some(Allegiance::Neutral),
            _ => None,
        })
        .unwrap_or(Allegiance::Enemy);
    let size = flags
        .iter()
        .find_map(|flag| match flag {
            TokenFlag::Large => Some(2),
            TokenFlag::Huge => Some(3),
            TokenFlag::Gargantuan => Some(4),
            TokenFlag::Colossal => Some(6),
            _ => None,
        })
        .unwrap_or(1);
    Ok(Token {
        id,
        name,
        at,
        size,
        allegiance,
        hidden: flags.contains(&TokenFlag::Hidden),
        line: args.line,
    })
}

fn corridor(args: &mut Args) -> Result<Corridor, Diagnostic> {
    let waypoints = args.arrow_list("a waypoint (`X,Y` or a wall spot like `2.east@3`)")?;
    let width = args
        .options::<NoFlags>(&[Setting::Width])?
        .setting(Setting::Width)
        .unwrap_or(1);
    Ok(Corridor {
        waypoints,
        width,
        line: args.line,
    })
}

fn wall(args: &mut Args) -> Result<Wall, Diagnostic> {
    let corners = args.arrow_list("a wall corner `X,Y`")?;
    Ok(Wall {
        corners,
        line: args.line,
    })
}

fn door(args: &mut Args) -> Result<Door, Diagnostic> {
    let position = match args.optional::<Anchor>() {
        Some(anchor) => DoorPosition::Anchor(anchor),
        None => DoorPosition::Line {
            start: args.value("a wall spot like `2.east@3`, or a corner `X,Y`")?,
            orientation: args.word("`v` (down) or `h` (right)")?,
        },
    };
    let options = args.options::<DoorKind>(&[Setting::Width])?;
    if options.flags.len() > 1 {
        return Err(args.error("a door has one kind"));
    }
    Ok(Door {
        position,
        kind: options.flags.first().copied().unwrap_or(DoorKind::Door),
        width: options.setting(Setting::Width).unwrap_or(1),
        line: args.line,
    })
}

/// `[room.]side@offset`
impl FromStr for Anchor {
    type Err = String;
    fn from_str(word: &str) -> Result<Self, String> {
        let invalid = || format!("`{word}` is not a wall spot like `2.east@3`");
        let (wall, offset) = word.split_once('@').ok_or_else(invalid)?;
        let (room, side) = match wall.rsplit_once('.') {
            Some((room, side)) => (Some(room.to_string()), side),
            None => (None, wall),
        };
        let side = side.parse().map_err(|_| {
            format!(
                "{}; the side must be one of: {}",
                invalid(),
                Side::VARIANTS.join(", ")
            )
        })?;
        Ok(Anchor {
            room,
            side,
            offset: offset.parse().map_err(|_| invalid())?,
        })
    }
}

impl FromStr for Waypoint {
    type Err = String;
    fn from_str(word: &str) -> Result<Self, String> {
        if word.contains('@') {
            word.parse().map(Waypoint::Anchor)
        } else {
            word.parse().map(Waypoint::Square)
        }
    }
}

/// For statements that take settings but no flags.
#[derive(strum::EnumString, strum::VariantNames)]
enum NoFlags {}

/// The words after a statement's required arguments.
struct Options<F> {
    flags: Vec<F>,
    settings: Vec<(Setting, i32)>,
}

impl<F> Options<F> {
    fn setting(&self, wanted: Setting) -> Option<i32> {
        self.settings
            .iter()
            .find(|(setting, _)| *setting == wanted)
            .map(|(_, value)| *value)
    }
}

/// Reads one line's words in order. Every error carries the line number.
struct Args {
    line: usize,
    words: Vec<Word>,
    /// Index of the next unread word; the keyword is word 0.
    next: usize,
}

impl Args {
    fn new(line: &Line) -> Self {
        Args {
            line: line.number,
            words: line.words.clone(),
            next: 1,
        }
    }

    fn error(&self, message: impl Into<String>) -> Diagnostic {
        Diagnostic::new(self.line, message)
    }

    fn peek_bare(&self) -> Option<&str> {
        match self.words.get(self.next) {
            Some(Word::Bare(word)) => Some(word),
            _ => None,
        }
    }

    fn bare(&mut self, what: &str) -> Result<String, Diagnostic> {
        let word = match self.words.get(self.next) {
            Some(Word::Bare(word)) => word.clone(),
            Some(Word::Quoted(text)) => {
                return Err(self.error(format!("expected {what}, found \"{text}\"")));
            }
            None => return Err(self.error(format!("expected {what} at the end of the line"))),
        };
        self.next += 1;
        Ok(word)
    }

    /// A required value such as a point or a size.
    fn value<T: FromStr<Err = String>>(&mut self, what: &str) -> Result<T, Diagnostic> {
        let word = self.bare(what)?;
        word.parse()
            .map_err(|reason| self.error(format!("expected {what}: {reason}")))
    }

    /// A required enum word.
    fn word<T: FromStr + VariantNames>(&mut self, what: &str) -> Result<T, Diagnostic> {
        let word = self.bare(what)?;
        word.parse().map_err(|_| {
            self.error(format!(
                "expected {what}, found `{word}`; use one of: {}",
                T::VARIANTS.join(", ")
            ))
        })
    }

    /// The next word, if it parses as `T`.
    fn optional<T: FromStr>(&mut self) -> Option<T> {
        let parsed = self.peek_bare()?.parse().ok()?;
        self.next += 1;
        Some(parsed)
    }

    fn text(&mut self, what: &str) -> Result<String, Diagnostic> {
        self.optional_text()
            .ok_or_else(|| self.error(format!("expected {what} in quotes")))
    }

    fn optional_text(&mut self) -> Option<String> {
        let Some(Word::Quoted(text)) = self.words.get(self.next) else {
            return None;
        };
        self.next += 1;
        Some(text.clone())
    }

    /// `A -> B [-> C ...]`
    fn arrow_list<T: FromStr<Err = String>>(&mut self, what: &str) -> Result<Vec<T>, Diagnostic> {
        let mut items = vec![self.value(what)?];
        while self.peek_bare() == Some("->") {
            self.next += 1;
            items.push(self.value(what)?);
        }
        if items.len() < 2 {
            return Err(self.error(format!("expected `->` and {what}")));
        }
        Ok(items)
    }

    /// The rest of the line: flags of type `F` and `name=N` settings from `allowed`.
    fn options<F: FromStr + VariantNames>(
        &mut self,
        allowed: &[Setting],
    ) -> Result<Options<F>, Diagnostic> {
        let mut options = Options {
            flags: Vec::new(),
            settings: Vec::new(),
        };
        while let Some(word) = self.peek_bare().map(str::to_string) {
            self.next += 1;
            if let Some((name, value)) = word.split_once('=') {
                let setting = name
                    .parse()
                    .ok()
                    .filter(|setting| allowed.contains(setting));
                let value = value.parse().ok().filter(|value: &i32| *value >= 1);
                match (setting, value) {
                    (Some(setting), Some(value)) => options.settings.push((setting, value)),
                    (None, _) => {
                        return Err(self.error(format!(
                            "unknown setting `{name}`{}",
                            list_settings(allowed)
                        )));
                    }
                    (_, None) => {
                        return Err(
                            self.error(format!("`{word}` needs a whole number of at least 1"))
                        );
                    }
                }
            } else {
                let flag = word.parse().map_err(|_| {
                    let flags = if F::VARIANTS.is_empty() {
                        "none".to_string()
                    } else {
                        F::VARIANTS.join(", ")
                    };
                    self.error(format!(
                        "unknown option `{word}`; flags here: {flags}{}",
                        list_settings(allowed)
                    ))
                })?;
                options.flags.push(flag);
            }
        }
        Ok(options)
    }

    fn finish(&self) -> Result<(), Diagnostic> {
        match self.words.get(self.next) {
            None => Ok(()),
            Some(Word::Bare(word)) => Err(self.error(format!("unexpected `{word}`"))),
            Some(Word::Quoted(text)) => Err(self.error(format!("unexpected text \"{text}\""))),
        }
    }
}

fn list_settings(allowed: &[Setting]) -> String {
    match allowed {
        [] => String::new(),
        _ => format!(
            "; settings here: {}",
            allowed
                .iter()
                .map(|setting| format!("{}=N", setting.as_ref()))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rooms_and_their_contents() {
        let source = r#"
map "Test"
room 1 "Hall" 0,0 8x6 battle margin=3
  note "Dusty."
  pillar 2,2
  water 0,4 8x2
  door east@2 locked
  phase "Ambush"
    token G1 3,3 "Goblin" large npc
room 2 "Cave" cells 10,0
  |#..#
  |.~~.
corridor 1.east@2 -> 2.west@1 width=2
"#;
        let map = parse(source).unwrap();
        assert_eq!(map.title.as_deref(), Some("Test"));
        let hall = &map.rooms[0];
        assert!(hall.battle);
        assert_eq!(hall.margin, 3);
        assert_eq!(hall.contents.features.len(), 2);
        assert_eq!(hall.doors[0].kind, DoorKind::Locked);
        let goblin = &hall.phases[0].contents.tokens[0];
        assert_eq!((goblin.size, goblin.allegiance), (2, Allegiance::Npc));
        assert_eq!(map.rooms[1].shape.squares().len(), 6);
        assert_eq!(map.corridors[0].width, 2);
    }

    #[test]
    fn errors_name_the_line_and_the_choices() {
        let errors =
            parse("room 1 \"A\" 0,0 3x3\n  pilar 1,1\n  door east@1 width 2\n").unwrap_err();
        assert_eq!(errors[0].line, 2);
        assert!(errors[0].message.contains("pillar"));
        assert_eq!(errors[1].line, 3);
        assert!(errors[1].message.contains("width=N"));
    }

    #[test]
    fn outside_takes_a_shape_but_not_cells() {
        let map = parse("outside 0,0 4x3\n").unwrap();
        let expected = Shape::Rect(Rect::new(
            Point::new(0, 0),
            Size {
                width: 4,
                height: 3,
            },
        ));
        assert_eq!(map.outside[0].shape, expected);
        let errors = parse("outside cells 0,0\n").unwrap_err();
        assert!(errors[0].message.contains("only for rooms"), "{errors:?}");
    }

    #[test]
    fn outdoors_marks_a_room_open_to_the_sky() {
        let map = parse("room 1 \"Yard\" 0,0 4x4 outdoors\nroom 2 \"Hall\" 4,0 4x4\n").unwrap();
        assert!(map.rooms[0].outdoors);
        assert!(!map.rooms[1].outdoors);
    }

    #[test]
    fn all_is_the_whole_room_for_terrain_in_a_room() {
        let map = parse("room 1 \"A\" 0,0 4x4\n  water all\n").unwrap();
        assert_eq!(map.rooms[0].contents.features[0].shape, Shape::WholeRoom);
        let errors = parse("water all\n").unwrap_err();
        assert!(errors[0].message.contains("inside a room"), "{errors:?}");
        let errors = parse("room 1 \"A\" 0,0 4x4\n  chest all\n").unwrap_err();
        assert!(errors[0].message.contains("terrain"), "{errors:?}");
        let errors = parse("room 1 \"A\" all\n").unwrap_err();
        assert!(
            errors[0].message.contains("not a room's shape"),
            "{errors:?}"
        );
        let errors = parse("outside all\n").unwrap_err();
        assert!(errors[0].message.contains("inside a room"), "{errors:?}");
    }

    #[test]
    fn percent_in_a_cells_row_is_collapsed() {
        let map = parse("room 1 \"Cave\" cells 0,0\n  |.%.\n").unwrap();
        let Shape::Cells { rows, .. } = &map.rooms[0].shape else {
            panic!("{:?}", map.rooms[0].shape);
        };
        assert_eq!(
            rows[0],
            [CellChar::Floor, CellChar::Collapsed, CellChar::Floor]
        );
    }

    #[test]
    fn a_missing_shape_lists_the_shape_keywords_the_line_takes() {
        let errors = parse("water\nroom 1 \"A\"\n").unwrap_err();
        let top = "a shape (`X,Y`, `X,Y WxH`, `circle`, `poly`)";
        let room = "a shape (`X,Y`, `X,Y WxH`, `circle`, `poly`, `cells`)";
        assert!(errors[0].message.contains(top), "{errors:?}");
        assert!(errors[1].message.contains(room), "{errors:?}");
        let errors = parse("room 1 \"A\" 0,0 4x4\n  water\n").unwrap_err();
        let terrain_in_room = "a shape (`X,Y`, `X,Y WxH`, `circle`, `poly`, `all`)";
        assert!(errors[0].message.contains(terrain_in_room), "{errors:?}");
    }

    #[test]
    fn a_missing_outside_shape_offers_only_shapes_outside_accepts() {
        let errors = parse("outside\n").unwrap_err();
        let message = &errors[0].message;
        assert!(message.contains("a shape"), "{errors:?}");
        assert!(!message.contains("`all`"), "{errors:?}");
        assert!(!message.contains("`cells`"), "{errors:?}");
    }

    #[test]
    fn misplaced_keywords_say_where_they_go() {
        let errors =
            parse("label 1,1\nroom 1 \"A\" 0,0 3x3\n  room 2 \"B\" 5,5 1x1\n").unwrap_err();
        assert!(errors[0].message.contains("belongs at: room"));
        assert!(errors[1].message.contains("belongs at: top"));
    }
}
