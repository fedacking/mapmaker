<!--
  GENERATED FILE: do not edit by hand.
  build.rs writes it on every `cargo build`, from the doc comments in
  crates/format/src/vocab.rs (keywords and options), the text in
  crates/format/src/manual.rs, and the CLI definition in src/cli.rs.
-->

# mapmaker manual

A `.dungeon` file describes a dungeon one line at a time. Each line starts with a keyword (`room`, `door`, `pillar`, ...). Indenting a line with spaces puts it inside the `room` or `phase` above it. `#` starts a comment, except inside quotes and `|` rows. Quoted text may use `\"` for a quote, `\\` for a backslash and `\n` for a line break.

After the keyword come its required words, then an optional "TEXT", then flags and `NAME=N` settings in any order.

**Coordinates.** One unit is one square. `X,Y` names a square, or the grid corner at its top-left. X grows to the right and Y grows downward; negative numbers are fine. Rooms use map coordinates. Everything inside a room uses coordinates relative to the room's top-left corner.

## Contents

- [`map`](#map)
- [`scale`](#scale)
- [`note`](#note)
- [`room`](#room)
- [`label`](#label)
- [`phase`](#phase)
- [`corridor`](#corridor)
- [`outside`](#outside)
- [`door`](#door)
- [`wall`](#wall)
- [`token`](#token)
- [Features](#features)
- [Shapes](#shapes)
- [Wall spots](#wall-spots)
- [Door kinds](#door-kinds)
- [Token flags](#token-flags)
- [Room flags and settings](#room-flags-and-settings)
- [Command line](#command-line)

## Statements

### map

```text
map "TITLE"
```

*Allowed:* not indented.

Sets the dungeon's title, shown at the top of the overview. Without it
the overview is titled "Dungeon".

```dungeon
map "The Drowned Chapel"
```

### scale

```text
scale "TEXT"
```

*Allowed:* not indented.

Sets the text of the scale line printed on every map, after
"1 square = ". The default is `5 ft (1.5 m)`. It is only a caption: one
square is always one grid unit.

```dungeon
scale "5 ft (1.5 m)"
```

### note

```text
note "TEXT"
```

*Allowed:* not indented; indented under a `room` line; indented under a `phase` line.

Adds a paragraph for the GM. At the top level it goes at the top of the
overview's key; in a room, under that room in the key; in a phase, under
that phase's battle map when it is rendered with `--gm`. Use several
`note` lines for several paragraphs.

```dungeon
note "A flooded shrine, now a sahuagin lair."
room 1 "Guard Post" 0,0 6x4
  note "Two sahuagin dice with fish bones."
```

### room

```text
room ID "NAME" SHAPE [FLAGS] [margin=N]
```

*Allowed:* not indented.

Places a room. Lines indented under it describe what is inside.

ID is shown on the overview and in the key (`1`, `12b`, `A`); it must be
unique and may not contain `.`, `@` or `,`. SHAPE is one of the *Shapes*
and uses absolute coordinates. Everything indented under the room uses
coordinates relative to the room's top-left corner (the corner of its
bounding box), so moving the room moves its contents.

FLAGS are *Room flags*: `battle` makes a battle map for the room (a room
with phases gets one per phase without it), and `outdoors` opens the
room to the sky. `margin=N` sets how many squares around the room the
battle map shows (default 2).

```dungeon
room 1 "Collapsed Stair" 0,0 6x6
room 2 "Reliquary" circle 14,4 r4 battle margin=3
room 3 "Eel Grotto" cells 0,10
  |##....##
  |#..~~..#
  |..~==~..
  |##....##
room 4 "Cloister" 20,0 6x6 outdoors
```

### label

```text
label X,Y
```

*Allowed:* indented under a `room` line.

Puts the room's number on square X,Y (relative to the room) instead of
the automatic spot: the centre, or the nearest square clear of objects
and away from the walls. A room takes one `label`.

```dungeon
room 1 "Hall" 0,0 6x4
  label 1,1
```

### phase

```text
phase "NAME"
```

*Allowed:* indented under a `room` line.

Starts a stage of a fight; each phase becomes its own battle map. Indent
features, tokens, walls and notes under it. A phase's map shows the
room's own contents plus that phase's contents. Phases do not build on
each other: repeat anything a later phase should keep. Phase maps are
numbered from 1 in file order.

```dungeon
room 3 "Flooded Nave" 0,0 12x10
  water 0,5 12x5
  phase "Ambush"
    token S1 3,8 "Sahuagin"
  phase "The Sluice Opens"
    water 0,0 12x10
    token E1 5,6 "Giant moray eel" large
```

### corridor

```text
corridor WAYPOINT -> WAYPOINT [-> WAYPOINT ...] [width=N]
```

*Allowed:* not indented.

Draws a passage through the waypoints, using only horizontal and
vertical runs. A waypoint is a *Wall spot* or a square `X,Y` (the
passage's top-left square there). Between two wall spots the corridor
bends by itself (an L or a Z); add squares to steer it. `width=N` is in
squares (default 1). Where a corridor meets a room without a `door`,
the wall gets a plain opening. Corridors that touch merge.

```dungeon
room 1 "Stair" 0,0 6x6
room 2 "Guard Post" 10,4 6x5
corridor 1.east@2 -> 2.west@2
corridor 1.south@2 -> 3,9 -> 12,9 -> 2.south@2 width=2
```

### outside

```text
outside SHAPE
```

*Allowed:* not indented.

Marks open ground outside any building: a street, a yard, a field. It is
drawn as ground instead of rock, so doors can open onto it. A corridor is
built like a room: it is walled where it meets the ground, and opens onto
it only where a `door` stands, such as an arch at its end
(`door X,Y h arch`). Rooms and corridors cover it, so one `outside` area
can lie under a whole building. SHAPE is one of the *Shapes* (not
`cells`), in map coordinates. Where the ground meets rock there is no
wall; draw a `wall` for a fence.

```dungeon
outside 0,0 18x12
room 1 "Lobby" 4,2 8x6
  door south@3 double width=2
```

### door

```text
door SPOT [KIND] [width=N]
door X,Y v|h [KIND] [width=N]
```

*Allowed:* not indented; indented under a `room` line.

Puts a door in a wall. The first form uses a *Wall spot*; inside a room
the room id may be left out (`door east@2`). The second form puts it on
the grid line starting at corner X,Y, running down (`v`) or right
(`h`); inside a room X,Y is relative to the room. Use it between rooms
that share a wall or on interior walls. KIND is a *Door kind* (default
`door`); `width=N` is in squares (default 1).

```dungeon
room 1 "Stair" 0,0 6x6
  door east@2
room 2 "Guard Post" 10,0 6x6
room 3 "Pantry" 16,0 4x6
corridor 1.east@2 -> 2.west@2
door 2.west@2 locked
door 16,1 v double width=2
```

### wall

```text
wall X,Y -> X,Y [-> X,Y ...]
```

*Allowed:* not indented; indented under a `room` line; indented under a `phase` line.

Draws a wall along grid lines, such as a partition inside a room. The
points are grid corners, relative to the room inside a room or phase,
and each step must be horizontal or vertical.

```dungeon
room 1 "Barracks" 0,0 8x6
  wall 4,0 -> 4,4
```

### token

```text
token ID X,Y ["NAME"] [FLAGS]
```

*Allowed:* indented under a `room` line; indented under a `phase` line.

Places a creature on battle maps; tokens never appear on the overview.
ID is printed on the token, so keep it short (`S1`); NAME goes in the
legend. X,Y is the token's top-left square, relative to the room.
FLAGS are *Token flags*; a token is an enemy and one square unless told
otherwise.

```dungeon
room 1 "Lair" 0,0 8x8
  token G1 2,2 "Goblin"
  token O1 4,4 "Ogre" large
  token K1 1,6 "Captive" npc hidden
```

## Features

```text
KIND SHAPE ["LABEL"] [FLAGS]
```

Puts terrain or an object on the map. *Allowed:* not indented; indented under a `room` line; indented under a `phase` line. The line starts with the kind itself. SHAPE is any of the *Shapes* except `cells`; objects fill the shape's bounding box. LABEL is a caption, shown on GM maps only (except for `text`).

| Kind | Layer | Meaning |
|---|---|---|
| `water` | terrain | Shallow water. |
| `deep` | terrain | Deep water. |
| `rubble` | terrain | Rubble or other difficult ground. |
| `pit` | terrain | A pit or chasm. |
| `void` | terrain | Open to the level below, like the floor of a gallery over a double-height hall: a drop you can see across. Unlike `pit`, the floor below is in view, so it is drawn pale with a dashed edge. |
| `collapsed` | terrain | Collapsed or closed-off space: a cave-in, a sealed wing, anything out of play. Nothing crosses it and it blocks sight, so it is drawn dark and dense over the grid. A room it fills completely (`collapsed all`) is closed: the overview drops its number, the key lists it under Closed, and it gets no battle map, even with `battle` or phases. |
| `lava` | terrain | Lava. |
| `mud` | terrain | Mud. |
| `ice` | terrain | Ice. |
| `pillar` | object | A solid column. |
| `statue` | object | A statue on a plinth. |
| `altar` | object | An altar or stone block. |
| `chest` | object | A chest. |
| `trap` | object | A trap. Always GM-only, as if marked `hidden`. |
| `stairs` | object | Stairs. The `up`/`down` and direction flags say which way they go. |
| `brazier` | object | A lit brazier. |
| `well` | object | A well. |
| `fountain` | object | A fountain. |
| `throne` | object | A throne. |
| `table` | object | A table. |
| `bed` | object | A bed. |
| `crate` | object | A crate. |
| `barrel` | object | A barrel. |
| `text` | object | Free text. Needs a "LABEL", which unlike other labels shows on player maps too. |

Flags:

| Flag | Meaning |
|---|---|
| `hidden` | Show on GM maps only. |
| `up` | Stairs only: they climb (the default). |
| `down` | Stairs only: they descend. |
| `north` | Stairs only: you walk north on them. Default: along the longer side. |
| `south` | Stairs only: you walk south on them. |
| `east` | Stairs only: you walk east on them. |
| `west` | Stairs only: you walk west on them. |

```dungeon
room 1 "Shrine" 0,0 10x8
  water 0,5 10x3
  pillar 2,2
  statue 4,1 2x2 "Dagon idol"
  trap 5,4 "Pressure plate"
  stairs 8,0 2x3 down south
  chest 1,1 hidden
```

## Shapes

| Shape | Meaning |
|---|---|
| `X,Y` | The single square X,Y. |
| `X,Y WxH` | A rectangle W squares wide and H tall, with its top-left square at X,Y. |
| `circle` | `circle CX,CY rR`: the squares whose centres are within R of the grid corner CX,CY. |
| `poly` | `poly X,Y X,Y X,Y ...`: the squares whose centres are inside the polygon through three or more grid corners. |
| `cells` | `cells X,Y`: rooms only. The shape is drawn in `\|` rows indented under the room, one character per square, with the first row's first character at X,Y. Rows may differ in length. |
| `all` | `all`: terrain in a room or phase only. Every square of the room, so `void all` opens the whole room to the level below. |

Characters in `cells` rows (each row starts with `|`):

| Character | Meaning |
|---|---|
| `.` | Floor. |
| `#` | Rock: not part of the room. |
| `~` | Floor with shallow water. |
| `=` | Floor with deep water. |
| `:` | Floor with rubble. |
| `_` | Floor with a pit. |
| `v` | Floor open to the level below (`void`). |
| `%` | Part of the room, but collapsed (`collapsed`). |
| `O` | Floor with a pillar. |

## Wall spots

A wall spot names a place on a room's wall: `ROOM.SIDE@OFFSET`. For example, `2.east@3` is room 2's east wall, 3 squares from its top. Offsets are measured on the room's bounding box; on round and irregular rooms the passage reaches inward until it meets floor.

| Side | Meaning |
|---|---|
| `north` | The top wall; the offset counts from its left end. |
| `south` | The bottom wall; the offset counts from its left end. |
| `east` | The right wall; the offset counts from its top end. |
| `west` | The left wall; the offset counts from its top end. |

## Door kinds

| Kind | Meaning |
|---|---|
| `door` | An ordinary door (the default). |
| `locked` | A locked door. |
| `double` | Double doors. |
| `secret` | A secret door. Players see solid wall, and a corridor leaving through it is left off that room's player battle map. GMs see an S. |
| `arch` | An open archway. |
| `portcullis` | A portcullis. |

Directions for `door X,Y v|h`:

| Word | Meaning |
|---|---|
| `v` | Down from X,Y, along a vertical grid line. |
| `h` | Right from X,Y, along a horizontal grid line. |

## Token flags

| Flag | Meaning |
|---|---|
| `enemy` | Red token (the default). |
| `ally` | Blue token, for PCs and their allies. |
| `npc` | Green token. |
| `neutral` | Grey token. |
| `large` | 2×2 squares. |
| `huge` | 3×3 squares. |
| `gargantuan` | 4×4 squares. |
| `colossal` | 6×6 squares. |
| `hidden` | Show only with `--gm`. |

## Room flags and settings

| Flag | Meaning |
|---|---|
| `battle` | Make a battle map for this room. |
| `outdoors` | Open to the sky, like a courtyard or a cloister garth: its floor is drawn as outdoor ground, the same as `outside`. |

| Setting | Meaning |
|---|---|
| `width` | `corridor` and `door`: width in squares (default 1). |
| `margin` | `room`: squares shown around the room on its battle map (default 2). |

## Command line

```text
Dungeon maps from a text description

Usage: mapmaker <COMMAND>

Commands:
  render  Write the GM overview and the battle maps as SVG files
  check   Report errors and layout warnings without writing anything
  ascii   Print a text preview, one character per square, with coordinate rulers
  manual  Print the reference manual (the same text as MANUAL.md)
  help    Print this message or the help of the given subcommand(s)

Options:
  -h, --help
          Print help

  -V, --version
          Print version
```

### mapmaker render

```text
Write the GM overview and the battle maps as SVG files.

Writes NAME-overview.svg (the numbered map with its room key) and, for each room with a battle map, NAME-ROOM.svg or one NAME-ROOM-pN-PHASE.svg per phase. Battle maps are for players: traps, hidden features and tokens, secret doors, labels other than `text`, and corridors behind secret doors are left off unless --gm is given.

Usage: mapmaker render [OPTIONS] <FILE>

Arguments:
  <FILE>
          The .dungeon file

Options:
  -o, --out <OUT>
          Directory for the SVG files; defaults to the input file's directory

      --gm
          Draw battle maps for the GM, showing everything

      --px <PX>
          Pixels per square on the overview
          
          [default: 28]

      --battle-px <BATTLE_PX>
          Pixels per square on battle maps
          
          [default: 60]

  -h, --help
          Print help (see a summary with '-h')
```

### mapmaker check

```text
Report errors and layout warnings without writing anything

Usage: mapmaker check <FILE>

Arguments:
  <FILE>
          The .dungeon file

Options:
  -h, --help
          Print help
```

### mapmaker ascii

```text
Print a text preview, one character per square, with coordinate rulers

Usage: mapmaker ascii [OPTIONS] <FILE>

Arguments:
  <FILE>
          The .dungeon file

Options:
      --room <ROOM>
          Preview this room's battle map instead of the whole dungeon

      --phase <PHASE>
          With --room: preview this phase, counting from 1

      --gm
          With --room: show what players can't see

  -h, --help
          Print help
```

### mapmaker manual

```text
Print the reference manual (the same text as MANUAL.md)

Usage: mapmaker manual

Options:
  -h, --help
          Print help
```
