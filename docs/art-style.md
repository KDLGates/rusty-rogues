# The look: lamp and mist

How the world is drawn, and the rules a new place, creature or prop follows so that it belongs with the rest.
It holds underground, in towns and on open ground at night alike. Tuning numbers live in the code named here.

## In one picture

A stone model on a table, lit by one lamp. Pixel art gives every surface its colour; real shape gives it light and
shadow; mist takes the rest. The camera looks down from a little to the south, focused on the lamplighter.

## Rules

1. **Nothing is a flat cut-out.** Whatever stands up off the ground has a shape of its own, modelled for what it is.
   Depth is sculpted, never the front pushed straight back: a head is round, a wing sweeps back, a cloak hangs behind.
2. **The front is a sprite.** Each figure is drawn at 16x16 first (`HI` in `tileset.rs`, letters of `hi_palette`, dark
   `k` outline, facing right) and must read as that. The model keeps the front pixel for pixel and drops the outline.
3. **Light comes from things in the scene.** The lamp, braziers, embers and windows are warm; everything away from them
   is cool. Light blends across tiles; no square of it may show.
4. **Never hide what can hurt.** Walls are cut low where a room lies behind them. The mist thins over figures, stays off
   the lamp's pool and is never thick enough to lose a foe in. Bars, names, numbers and warnings are drawn over the lens.
5. **Dark is blue, not black, where the ground goes on.** Unseen ground is dark with mist drifting in it.
6. **Texture runs across tiles.** Ground and walls are cut from seamless panels eight tiles wide, so the grid doesn't show.
7. **Size tells rank.** The lamplighter is modestly bigger than a goblin and has a touch more of the sprite about them;
   a boss is half as big again. `MonsterDef::scale` holds it.
8. **Colour is spent on what matters.** Stone and earth are muted; blood, cloth, gold and foes' eyes are not.

## Where each thing is made

| To add | Do this |
| --- | --- |
| A creature or a townsperson | Draw the sprite, then add its row to `SCULPTS` in `src/sculpt.rs`; a test fails until it has one. Name regions small to large: held things, ears and limbs first, then the head, then the body. `Upright` turns a region like a pot, `Lying` is for bodies seen from the side, `Slab` for blades and boards; `Lump`s add what the front hides, such as far legs |
| A townsperson's portrait | A 48x48 painting in `tools/paint_portraits.py`, which writes `assets/portraits/`; keep their sprite's colours and marks, light them from the upper right, and set them against their own place |
| Something that hangs on a wall | The same, through `Form::Hanging`: a rod, a board or cloth in folds, not a picture. It casts its shadow by itself |
| A door | Blocks of stone and planks in `src/door.rs`, drawn and lit with the walls; its faces are panels in `src/masonry.rs`. It stands no taller than a thin wall, and a shut one must show its wood from every side |
| A tree or another landmark on open ground | The same, and a line in `landmark` in `src/render.rs`. Vary size, place and facing by the tile (`growth`) so no two in a row match; `Sculpt::rough` makes leaves of a ball |
| Something on the floor | A `voxel::Prop`, built from shapes and drawn as stacked slices |
| A hole in the ground | Real depth: walls and floor below ground level, drawn before the ground so the near edge hides what it should. `draw_stair` in `src/render.rs` is the example; prefer a flight that comes towards the camera, which shows tread and riser |
| A kind of stone or ground | A panel in `src/masonry.rs`: colour and height, from which the lamp picks out each stone |
| A place | A palette in `src/content/themes.rs`: its torch, stone and dark. The mist and the lens are the same everywhere |

## By kind of place

- **Dungeons.** Walls stand well above head height at the back of a room and are cut low at the front. The dark is close.
- **Towns.** Buildings are seen into, like a doll's house. Windows and signs are the warm spots; grass and lanes tie the
  yards together. Townsfolk are drawn exactly as creatures are.
- **Open ground at night.** No walls make the dark, so the palette does: raise `Palette::night`, which darkens
  everything beyond the lamp to moonlit blue. Edges are made of what grows: a forest is trees two or three deep
  with clearings between, a moor is open with stones and pools as its landmarks. Keep paths the lightest ground.
- **Water** lies below its banks: the far bank shows its earth.

## Checking a change

Render it (`--batch`, see CLAUDE.md) at the normal zoom, not only close up, in a lit room, at the edge of the lamp's
light and in a crowd. `--dark K` shows any scene at night, from 0 to 1. A foe must be told from its neighbours by
shape alone. With Tilt-shift off there is no lens and no mist, and the scene must still be playable.
