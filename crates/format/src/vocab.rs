//! Every word with a fixed meaning in the format. Each enum is parsed from its
//! lowercase name, and each variant's doc comment is its entry in MANUAL.md;
//! code blocks tagged `dungeon` there are parsed and laid out by the tests.

use strum::{AsRefStr, EnumIter, EnumMessage, EnumString, VariantNames};

/// Where a line may appear.
#[derive(Clone, Copy, Debug, PartialEq, Eq, EnumIter, EnumMessage, AsRefStr)]
#[strum(serialize_all = "lowercase")]
pub enum Place {
    /// Not indented.
    Top,
    /// Indented under a `room` line.
    Room,
    /// Indented under a `phase` line.
    Phase,
}

/// The word a line starts with, other than a feature kind.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, EnumString, VariantNames, EnumIter, EnumMessage, AsRefStr,
)]
#[strum(serialize_all = "lowercase")]
pub enum Keyword {
    /// Sets the dungeon's title, shown at the top of the overview. Without it
    /// the overview is titled "Dungeon".
    ///
    /// ```dungeon
    /// map "The Drowned Chapel"
    /// ```
    #[strum(message = r#"map "TITLE""#)]
    Map,

    /// Sets the text of the scale line printed on every map, after
    /// "1 square = ". The default is `5 ft (1.5 m)`. It is only a caption: one
    /// square is always one grid unit.
    ///
    /// ```dungeon
    /// scale "5 ft (1.5 m)"
    /// ```
    #[strum(message = r#"scale "TEXT""#)]
    Scale,

    /// Adds a paragraph for the GM. At the top level it goes at the top of the
    /// overview's key; in a room, under that room in the key; in a phase, under
    /// that phase's battle map when it is rendered with `--gm`. Use several
    /// `note` lines for several paragraphs.
    ///
    /// ```dungeon
    /// note "A flooded shrine, now a sahuagin lair."
    /// room 1 "Guard Post" 0,0 6x4
    ///   note "Two sahuagin dice with fish bones."
    /// ```
    #[strum(message = r#"note "TEXT""#)]
    Note,

    /// Places a room. Lines indented under it describe what is inside.
    ///
    /// ID is shown on the overview and in the key (`1`, `12b`, `A`); it must be
    /// unique and may not contain `.`, `@` or `,`. SHAPE is one of the *Shapes*
    /// and uses absolute coordinates. Everything indented under the room uses
    /// coordinates relative to the room's top-left corner (the corner of its
    /// bounding box), so moving the room moves its contents.
    ///
    /// FLAGS are *Room flags*: `battle` makes a battle map for the room (a room
    /// with phases gets one per phase without it), and `outdoors` opens the
    /// room to the sky. `margin=N` sets how many squares around the room the
    /// battle map shows (default 2).
    ///
    /// ```dungeon
    /// room 1 "Collapsed Stair" 0,0 6x6
    /// room 2 "Reliquary" circle 14,4 r4 battle margin=3
    /// room 3 "Eel Grotto" cells 0,10
    ///   |##....##
    ///   |#..~~..#
    ///   |..~==~..
    ///   |##....##
    /// room 4 "Cloister" 20,0 6x6 outdoors
    /// ```
    #[strum(message = r#"room ID "NAME" SHAPE [FLAGS] [margin=N]"#)]
    Room,

    /// Puts the room's number on square X,Y (relative to the room) instead of
    /// the automatic spot: the centre, or the nearest square clear of objects
    /// and away from the walls. A room takes one `label`.
    ///
    /// ```dungeon
    /// room 1 "Hall" 0,0 6x4
    ///   label 1,1
    /// ```
    #[strum(message = "label X,Y")]
    Label,

    /// Starts a stage of a fight; each phase becomes its own battle map. Indent
    /// features, tokens, walls and notes under it. A phase's map shows the
    /// room's own contents plus that phase's contents. Phases do not build on
    /// each other: repeat anything a later phase should keep. Phase maps are
    /// numbered from 1 in file order.
    ///
    /// ```dungeon
    /// room 3 "Flooded Nave" 0,0 12x10
    ///   water 0,5 12x5
    ///   phase "Ambush"
    ///     token S1 3,8 "Sahuagin"
    ///   phase "The Sluice Opens"
    ///     water 0,0 12x10
    ///     token E1 5,6 "Giant moray eel" large
    /// ```
    #[strum(message = r#"phase "NAME""#)]
    Phase,

    /// Draws a passage through the waypoints, using only horizontal and
    /// vertical runs. A waypoint is a *Wall spot* or a square `X,Y` (the
    /// passage's top-left square there). Between two wall spots the corridor
    /// bends by itself (an L or a Z); add squares to steer it. `width=N` is in
    /// squares (default 1). Where a corridor meets a room without a `door`,
    /// the wall gets a plain opening. Corridors that touch merge.
    ///
    /// ```dungeon
    /// room 1 "Stair" 0,0 6x6
    /// room 2 "Guard Post" 10,4 6x5
    /// corridor 1.east@2 -> 2.west@2
    /// corridor 1.south@2 -> 3,9 -> 12,9 -> 2.south@2 width=2
    /// ```
    #[strum(message = "corridor WAYPOINT -> WAYPOINT [-> WAYPOINT ...] [width=N]")]
    Corridor,

    /// Marks open ground outside any building: a street, a yard, a field. It is
    /// drawn as ground instead of rock, so doors can open onto it. A corridor is
    /// built like a room: it is walled where it meets the ground, and opens onto
    /// it only where a `door` stands, such as an arch at its end
    /// (`door X,Y h arch`). Rooms and corridors cover it, so one `outside` area
    /// can lie under a whole building. SHAPE is one of the *Shapes* (not
    /// `cells`), in map coordinates. Where the ground meets rock there is no
    /// wall; draw a `wall` for a fence.
    ///
    /// ```dungeon
    /// outside 0,0 18x12
    /// room 1 "Lobby" 4,2 8x6
    ///   door south@3 double width=2
    /// ```
    #[strum(message = "outside SHAPE")]
    Outside,

    /// Puts a door in a wall. The first form uses a *Wall spot*; inside a room
    /// the room id may be left out (`door east@2`). The second form puts it on
    /// the grid line starting at corner X,Y, running down (`v`) or right
    /// (`h`); inside a room X,Y is relative to the room. Use it between rooms
    /// that share a wall or on interior walls. KIND is a *Door kind* (default
    /// `door`); `width=N` is in squares (default 1).
    ///
    /// ```dungeon
    /// room 1 "Stair" 0,0 6x6
    ///   door east@2
    /// room 2 "Guard Post" 10,0 6x6
    /// room 3 "Pantry" 16,0 4x6
    /// corridor 1.east@2 -> 2.west@2
    /// door 2.west@2 locked
    /// door 16,1 v double width=2
    /// ```
    #[strum(message = "door SPOT [KIND] [width=N]\ndoor X,Y v|h [KIND] [width=N]")]
    Door,

    /// Draws a wall along grid lines, such as a partition inside a room. The
    /// points are grid corners, relative to the room inside a room or phase,
    /// and each step must be horizontal or vertical.
    ///
    /// ```dungeon
    /// room 1 "Barracks" 0,0 8x6
    ///   wall 4,0 -> 4,4
    /// ```
    #[strum(message = "wall X,Y -> X,Y [-> X,Y ...]")]
    Wall,

    /// Places a creature on battle maps; tokens never appear on the overview.
    /// ID is printed on the token, so keep it short (`S1`); NAME goes in the
    /// legend. X,Y is the token's top-left square, relative to the room.
    /// FLAGS are *Token flags*; a token is an enemy and one square unless told
    /// otherwise.
    ///
    /// ```dungeon
    /// room 1 "Lair" 0,0 8x8
    ///   token G1 2,2 "Goblin"
    ///   token O1 4,4 "Ogre" large
    ///   token K1 1,6 "Captive" npc hidden
    /// ```
    #[strum(message = r#"token ID X,Y ["NAME"] [FLAGS]"#)]
    Token,
}

impl Keyword {
    /// Where lines starting with this keyword are allowed.
    pub fn places(self) -> &'static [Place] {
        use Place::*;
        match self {
            Keyword::Map
            | Keyword::Scale
            | Keyword::Room
            | Keyword::Corridor
            | Keyword::Outside => &[Top],
            Keyword::Label | Keyword::Phase => &[Room],
            Keyword::Door => &[Top, Room],
            Keyword::Token => &[Room, Phase],
            Keyword::Note | Keyword::Wall => &[Top, Room, Phase],
        }
    }
}

/// Features can go anywhere: the top level, a room, or a phase.
pub const FEATURE_PLACES: &[Place] = &[Place::Top, Place::Room, Place::Phase];

/// Whether a feature is ground or a thing standing on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, AsRefStr)]
#[strum(serialize_all = "lowercase")]
pub enum FeatureLayer {
    /// Drawn under objects; the grid shows through, except over `collapsed`.
    Terrain,
    /// Drawn on top of terrain.
    Object,
}

/// What a feature line puts on the map.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, EnumString, VariantNames, EnumIter, EnumMessage, AsRefStr,
)]
#[strum(serialize_all = "lowercase")]
pub enum FeatureKind {
    /// Shallow water.
    Water,
    /// Deep water.
    Deep,
    /// Rubble or other difficult ground.
    Rubble,
    /// A pit or chasm.
    Pit,
    /// Open to the level below, like the floor of a gallery over a
    /// double-height hall: a drop you can see across. Unlike `pit`, the floor
    /// below is in view, so it is drawn pale with a dashed edge.
    Void,
    /// Collapsed or closed-off space: a cave-in, a sealed wing, anything out
    /// of play. Nothing crosses it and it blocks sight, so it is drawn dark and
    /// dense over the grid. A room it fills completely (`collapsed all`) is
    /// closed: the overview drops its number, the key lists it under Closed,
    /// and it gets no battle map, even with `battle` or phases.
    Collapsed,
    /// Lava.
    Lava,
    /// Mud.
    Mud,
    /// Ice.
    Ice,
    /// A solid column.
    Pillar,
    /// A statue on a plinth.
    Statue,
    /// An altar or stone block.
    Altar,
    /// A chest.
    Chest,
    /// A trap. Always GM-only, as if marked `hidden`.
    Trap,
    /// Stairs. The `up`/`down` and direction flags say which way they go.
    Stairs,
    /// A lit brazier.
    Brazier,
    /// A well.
    Well,
    /// A fountain.
    Fountain,
    /// A throne.
    Throne,
    /// A table.
    Table,
    /// A bed.
    Bed,
    /// A crate.
    Crate,
    /// A barrel.
    Barrel,
    /// Free text. Needs a "LABEL", which unlike other labels shows on player maps too.
    Text,
}

impl FeatureKind {
    pub fn layer(self) -> FeatureLayer {
        use FeatureKind::*;
        match self {
            Water | Deep | Rubble | Pit | Void | Collapsed | Lava | Mud | Ice => {
                FeatureLayer::Terrain
            }
            _ => FeatureLayer::Object,
        }
    }
}

/// Optional words after a feature's shape and label.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, EnumString, VariantNames, EnumIter, EnumMessage, AsRefStr,
)]
#[strum(serialize_all = "lowercase")]
pub enum FeatureFlag {
    /// Show on GM maps only.
    Hidden,
    /// Stairs only: they climb (the default).
    Up,
    /// Stairs only: they descend.
    Down,
    /// Stairs only: you walk north on them. Default: along the longer side.
    North,
    /// Stairs only: you walk south on them.
    South,
    /// Stairs only: you walk east on them.
    East,
    /// Stairs only: you walk west on them.
    West,
}

/// A wall of a room's bounding box.
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    Hash,
    EnumString,
    VariantNames,
    EnumIter,
    EnumMessage,
    AsRefStr,
)]
#[strum(serialize_all = "lowercase")]
pub enum Side {
    /// The top wall; the offset counts from its left end.
    North,
    /// The bottom wall; the offset counts from its left end.
    South,
    /// The right wall; the offset counts from its top end.
    East,
    /// The left wall; the offset counts from its top end.
    West,
}

/// What kind of door a `door` line makes.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, EnumString, VariantNames, EnumIter, EnumMessage, AsRefStr,
)]
#[strum(serialize_all = "lowercase")]
pub enum DoorKind {
    /// An ordinary door (the default).
    Door,
    /// A locked door.
    Locked,
    /// Double doors.
    Double,
    /// A secret door. Players see solid wall, and a corridor leaving through it is left off that room's player battle map. GMs see an S.
    Secret,
    /// An open archway.
    Arch,
    /// A portcullis.
    Portcullis,
}

/// Which way a `door X,Y` line runs from its corner.
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    Hash,
    PartialOrd,
    Ord,
    EnumString,
    VariantNames,
    EnumIter,
    EnumMessage,
    AsRefStr,
)]
pub enum Orientation {
    /// Down from X,Y, along a vertical grid line.
    #[strum(serialize = "v")]
    Vertical,
    /// Right from X,Y, along a horizontal grid line.
    #[strum(serialize = "h")]
    Horizontal,
}

/// Optional words at the end of a `token` line.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, EnumString, VariantNames, EnumIter, EnumMessage, AsRefStr,
)]
#[strum(serialize_all = "lowercase")]
pub enum TokenFlag {
    /// Red token (the default).
    Enemy,
    /// Blue token, for PCs and their allies.
    Ally,
    /// Green token.
    Npc,
    /// Grey token.
    Neutral,
    /// 2×2 squares.
    Large,
    /// 3×3 squares.
    Huge,
    /// 4×4 squares.
    Gargantuan,
    /// 6×6 squares.
    Colossal,
    /// Show only with `--gm`.
    Hidden,
}

/// Optional words at the end of a `room` line.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, EnumString, VariantNames, EnumIter, EnumMessage, AsRefStr,
)]
#[strum(serialize_all = "lowercase")]
pub enum RoomFlag {
    /// Make a battle map for this room.
    Battle,
    /// Open to the sky, like a courtyard or a cloister garth: its floor is
    /// drawn as outdoor ground, the same as `outside`.
    Outdoors,
}

/// Numeric options, written `NAME=N` with no spaces.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, EnumString, VariantNames, EnumIter, EnumMessage, AsRefStr,
)]
#[strum(serialize_all = "lowercase")]
pub enum Setting {
    /// `corridor` and `door`: width in squares (default 1).
    Width,
    /// `room`: squares shown around the room on its battle map (default 2).
    Margin,
}

/// Words that start a shape, other than a bare `X,Y`.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, EnumString, VariantNames, EnumIter, EnumMessage, AsRefStr,
)]
#[strum(serialize_all = "lowercase")]
pub enum ShapeKeyword {
    /// `circle CX,CY rR`: the squares whose centres are within R of the grid corner CX,CY.
    Circle,
    /// `poly X,Y X,Y X,Y ...`: the squares whose centres are inside the polygon through three or more grid corners.
    Poly,
    /// `cells X,Y`: rooms only. The shape is drawn in `|` rows indented under the room, one character per square, with the first row's first character at X,Y. Rows may differ in length.
    Cells,
    /// `all`: terrain in a room or phase only. Every square of the room, so `void all` opens the whole room to the level below.
    All,
}

/// One character in a `cells` row.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, EnumString, VariantNames, EnumIter, EnumMessage, AsRefStr,
)]
pub enum CellChar {
    /// Floor.
    #[strum(serialize = ".")]
    Floor,
    /// Rock: not part of the room.
    #[strum(serialize = "#")]
    Rock,
    /// Floor with shallow water.
    #[strum(serialize = "~")]
    Water,
    /// Floor with deep water.
    #[strum(serialize = "=")]
    Deep,
    /// Floor with rubble.
    #[strum(serialize = ":")]
    Rubble,
    /// Floor with a pit.
    #[strum(serialize = "_")]
    Pit,
    /// Floor open to the level below (`void`).
    #[strum(serialize = "v")]
    Void,
    /// Part of the room, but collapsed (`collapsed`).
    #[strum(serialize = "%")]
    Collapsed,
    /// Floor with a pillar.
    #[strum(serialize = "O")]
    Pillar,
}

impl CellChar {
    pub fn is_floor(self) -> bool {
        self != CellChar::Rock
    }

    /// The feature this character puts on its square, if any.
    pub fn feature(self) -> Option<FeatureKind> {
        match self {
            CellChar::Floor | CellChar::Rock => None,
            CellChar::Water => Some(FeatureKind::Water),
            CellChar::Deep => Some(FeatureKind::Deep),
            CellChar::Rubble => Some(FeatureKind::Rubble),
            CellChar::Pit => Some(FeatureKind::Pit),
            CellChar::Void => Some(FeatureKind::Void),
            CellChar::Collapsed => Some(FeatureKind::Collapsed),
            CellChar::Pillar => Some(FeatureKind::Pillar),
        }
    }
}
