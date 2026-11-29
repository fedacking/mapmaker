# Roadmap

This file tracks features: what exists and what's planned. **Bugs go in the
issue tracker**, not here. When a planned item ships, move it to *Features*.

## Features (v0.1)

### Format
- [x] Line-based `.dungeon` files, one fact per line, `#` comments, indentation for nesting
- [x] Rooms at absolute grid coordinates; contents relative to the room's corner
- [x] Room shapes: rectangle, circle, polygon, `cells` (one character per square)
- [x] Terrain in `cells` rows: water, deep water, rubble, pit, void, collapsed, pillar
- [x] Corridors between wall spots (`room.side@offset`) with automatic L/Z bends
- [x] Corridor waypoints (`->`) and widths
- [x] Doors: plain, locked, double, secret, archway, portcullis; on wall spots or grid lines
- [x] Terrain areas: water, deep, rubble, pit, void, collapsed, lava, mud, ice
- [x] Terrain over a whole room (`all`)
- [x] Objects: pillar, statue, altar, chest, trap, stairs, brazier, well, fountain, throne, table, bed, crate, barrel, text
- [x] Interior walls along grid lines
- [x] Open ground outside buildings (`outside`)
- [x] Rooms open to the sky, like courtyards (`outdoors`)
- [x] Floor open to the level below (`void`): pale with a dashed edge, captioned on GM maps
- [x] Collapsed or closed-off space (`collapsed`): a dark hatch over the grid
- [x] Tokens with allegiance (enemy/ally/npc/neutral), PF sizes, hidden flag
- [x] Phases: one battle map per phase, each phase = base + its own content
- [x] Room and map notes for the key

### Output
- [x] GM overview SVG: numbered rooms, room key, secrets and traps marked
- [x] Battle map SVGs: lettered/numbered grid edges, title, token legend, configurable margin
- [x] Player-facing battle maps by default; `--gm` adds secrets, traps, labels, hidden tokens and phase notes
- [x] Passages behind a secret door hidden on that room's player map
- [x] Room numbers placed automatically to avoid objects; `label` override
- [x] Closed rooms (`collapsed all`): no number on the overview, listed under "Closed" in the key
- [x] Deterministic SVG output (stable diffs)

### Tooling
- [x] `check`: errors with line numbers; warnings for overlapping rooms, contents outside rooms, doors onto rock, corridors through unrelated rooms, tokens in collapsed space
- [x] `ascii`: terminal preview with coordinate rulers, per room and phase
- [x] Reference manual (MANUAL.md) generated on build from the vocabulary enums' doc comments and the CLI help; `manual` command

## Planned

### 0.2: Using it at the table
- [ ] `watch` command: re-render when the file changes (for Obsidian side-by-side)
- [ ] Player overview: overview with secrets, traps and notes removed
- [ ] Dark theme for screen display
- [ ] PNG export for screens or tools that don't take SVG
- [ ] Phases can change doors (portcullis drops, door bursts open)
- [ ] Phases can remove base features (`remove`), not only add
- [ ] Battle map crop override (`battle area X,Y WxH`) for fights spanning rooms and corridors

### 0.3: Richer maps
- [ ] Multiple levels in one file, with stairs linked between levels
- [ ] Diagonal corridors and walls at any angle
- [ ] Corridor routing that avoids rooms automatically
- [ ] Windows, curtains, bars, levers, and other wall/object symbols
- [ ] Custom objects (name + glyph/shape) declared in the file
- [ ] Even wall thickness where rooms share a wall
- [ ] Hatching only near walls (cleaner look) and a scale bar
- [ ] `ascii` shows interior walls and walls between rooms that touch

### 0.4: Writing it
- [ ] `fmt` command: canonical formatting for clean diffs
- [ ] `include "file"` for splitting large dungeons
- [ ] Syntax highlighting for VS Code
- [ ] Obsidian code-block integration (render a `dungeon` block inline)
- [ ] Machine-readable `check --json` output for editors and agents

### Project
- [x] License (MIT)
- [ ] CI (test + clippy + fmt), tagged releases
- [ ] Golden-file tests for SVG output
- [ ] Publish to crates.io

## Out of scope
- Graph-only output (Mermaid and similar)
- Mouse-driven editing
- AI image generation for the maps themselves
