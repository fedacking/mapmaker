# mapmaker

**Dungeon maps from a text file.**

Write your dungeon one fact per line. mapmaker draws it: a numbered map
for the GM and gridded battle maps for the table.

[Get it on GitHub](https://github.com/fedacking/mapmaker) · [Read the manual](https://github.com/fedacking/mapmaker/blob/master/MANUAL.md)

---

## What it's for

You're prepping a session. You know the dungeon: five rooms, a flooded
nave, an eel in a tidal pool, a secret door to the reliquary. You don't
want to spend an evening pushing walls around in a drawing program, and
you want to change room 3 next week without redrawing everything.

mapmaker turns a short `.dungeon` file into SVG maps:

- **A GM overview.** Every room numbered, with a key beside the map.
  Secret doors and traps are marked.
- **Battle maps.** One per set-piece room and phase, at 1 square = 5 ft,
  with lettered and numbered edges. Made for players: secret doors are
  plain wall, and traps and hidden monsters are left off.

The file is plain text, so it lives in git, diffs cleanly and sits in your
Obsidian vault next to your notes.

---

## An example: The Drowned Chapel

A flooded shrine of a forgotten sea god, now a sahuagin lair. Here is its
main room, the nave:

```dungeon
room 3 "Flooded Nave" 0,10 12x10 battle
  note "Knee-deep water (difficult terrain)."
  pillar 2,2
  pillar 9,2
  pillar 2,7
  pillar 9,7
  water 0,5 12x5
  statue 5,1 2x2 "Dagon idol"
  trap 5,4 "Pressure plate, opens sluice"
  phase "Ambush"
    token S1 3,8 "Sahuagin"
    token S2 8,8 "Sahuagin"
    token S3 6,9 "Sahuagin priest"
```

Rooms are placed on a grid and their contents go inside them. Corridors
join named spots on the walls and route themselves:

```dungeon
corridor 3.east@7 -> 4.west@4
door 3.east@7 secret
```

One command renders the whole dungeon:

```sh
mapmaker render drowned-chapel.dungeon
```

### The GM overview

![GM overview of The Drowned Chapel](drowned-chapel-overview.svg)

Five rooms, a numbered key, the trap and the secret door to the reliquary.
Click any map to open it full size.

### The battle maps

![Battle map: Flooded Nave, phase 1, Ambush](drowned-chapel-3-p1-ambush.svg)
![Battle map: Flooded Nave, phase 2, The Sluice Opens](drowned-chapel-3-p2-the-sluice-opens.svg)
![Battle map: Eel Grotto](drowned-chapel-5.svg)

The nave gets a map per phase: the ambush, then the sluice flooding the
room. The secret door shows as wall, and the eel hiding in the grotto
isn't drawn.

---

## Try it

```sh
git clone https://github.com/fedacking/mapmaker
cd mapmaker
cargo install --path .                            # installs mapmaker into ~/.cargo/bin
mapmaker check  examples/drowned-chapel.dungeon   # errors and layout warnings
mapmaker ascii  examples/drowned-chapel.dungeon   # preview in the terminal
mapmaker render examples/drowned-chapel.dungeon   # write the SVGs
```

`check` points at the line when a door opens onto rock or a corridor cuts
through the wrong room. `ascii` shows the map in your terminal while you
edit.

Free and open source under the MIT license.
[github.com/fedacking/mapmaker](https://github.com/fedacking/mapmaker)
