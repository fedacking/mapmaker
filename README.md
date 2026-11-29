# mapmaker

Turns a plain-text dungeon description into SVG maps:

- **GM overview**: every room numbered, with a room key beside the map. Secret doors and traps are marked.
- **Battle maps**: one per set-piece room and phase, at 1 square = 5 ft (1.5 m), with lettered and numbered grid edges. These are made for players to see: secret doors are drawn as plain wall, and passages behind them, traps, labels and hidden tokens are left off (`--gm` puts them back).

The format is placement-based, with one fact per line. You place rooms at grid coordinates and put their contents inside them. Corridors attach to named spots on room walls and route themselves. Git diffs stay small, and you can read the layout from the source.

It is a two-crate workspace. `crates/format` (`mapmaker-format`) holds the format: its vocabulary, the parser and the manual. The root crate holds layout, rendering and the command line. The only dependencies are `strum`, `clap` and `svg`.

```sh
cargo build --release
mapmaker check  examples/drowned-chapel.dungeon     # errors + layout warnings, with line numbers
mapmaker ascii  examples/drowned-chapel.dungeon     # terminal preview, one character per square
mapmaker ascii  examples/drowned-chapel.dungeon --room 3 --phase 2
mapmaker render examples/drowned-chapel.dungeon -o out [--gm] [--px 28] [--battle-px 60]
mapmaker manual                                     # print the reference manual
```

`render` writes `NAME-overview.svg`, plus `NAME-ROOM.svg` or `NAME-ROOM-pN-PHASE.svg` for each battle map. Output goes next to the input file unless you pass `-o`, so you can keep the `.dungeon` file in an Obsidian vault and embed the SVGs with `![[name-overview.svg]]`.

## Format

```
map "The Drowned Chapel"

room 3 "Flooded Nave" 0,10 12x10
  note "Knee-deep water (difficult terrain)."
  pillar 2,2
  water 0,5 12x5
  trap 5,4 "Pressure plate"
  phase "Ambush"
    token S1 3,8 "Sahuagin"

corridor 1.south@2 -> 3.north@2 width=2
door 3.east@7 secret
```

Every statement, option and shape is documented in **[MANUAL.md](MANUAL.md)**, which `cargo build` generates from the code. Every keyword, flag and character is an enum in `crates/format/src/vocab.rs`, and its doc comment is its manual entry. The parser reads those enums, and the tests parse and lay out every example in the manual, so the manual can't drift from what the parser accepts. `mapmaker manual` prints the same text.

Run `check` and `ascii` after every edit. `check` reports errors with line numbers. It also warns about overlapping rooms, contents outside their room, doors that open onto rock, corridors that cut through rooms they don't connect, and tokens standing in `collapsed` space. A door on a building's outer wall opens onto rock unless you mark the ground there with `outside` (a street, a yard); `examples/townhouse.dungeon` shows how.

## Roadmap and bugs

Planned features are in [ROADMAP.md](ROADMAP.md). Report bugs in the issue tracker.

## License

MIT. See [LICENSE](LICENSE).
