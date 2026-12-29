# Rusty Rogues: design

What the game is trying to be, the rules every change is held to, and where each system lives.
It deliberately carries no stats, prices or tuning numbers: those live in the code (the constants
and tables named below) and are the source of truth. The full as-built description with every table is
the Claude Doc "Rusty Rogues: Master Design Document" (reached from the project's Library); when it
and the code disagree, the code wins and the document is corrected. The world and tone are in
[resources/lore.md](../resources/lore.md); how to build, run and contribute is in the
[README](../README.md) and [CLAUDE.md](../CLAUDE.md).

Update this file in the same PR as any change that alters a pillar, a rule or the system map.

## What it is

A real-time, grid-based action roguelike. The lamplighter of a dying village, Hollowmere, descends
beneath the abbey, lays the Warden to rest at depth 5, gets the great bell's clapper up the old well from depth 7 and rings
it, then keeps going into caverns that never end. Depth is the score. The goal for the project: a
well-engineered, fast action roguelite that is compelling, fun, clever, well-designed, highly polished
and memorable.

## Pillars

1. **Real time on a grid.** Every creature acts on its own cooldown; nothing waits for the player.
   Fights are about timing: every blow is telegraphed, and stepping off the tile dodges it.
2. **Hard, never easy.** Diving is hard, exploring side rooms and features is medium, a full clear is a
   little easier, and no path is easy. The balance bot's gates in `src/balance.rs` hold this line. A failing
   gate is a signal to propose changing the gate to the owner, never a reason to soften the game quietly.
3. **Light means safety.** The lamp is the only light underground; each band of depth is darker than the last.
4. **A town worth protecting.** Hollowmere reacts to progress and is mended by the player's gold, for good.
5. **Blows you can feel.** Hitstop, flashes, lunges, sprays and floor stains on every hit; telegraphs on every
   monster; a dodge earns an opening that the next blow punishes.
6. **A miniature you could hold.** 16x16 pixel art given real shape: carved stone, modelled figures and props, one warm
   lamp and drifting mist under a tilt-shift lens. The rules are in [art-style.md](art-style.md).
7. **Variety, never power, across runs.** What carries between runs is records, unlocks and the town's repairs.
8. **Modular over hardcoded.** Content is data; the simulation never names a particular creature or theme.

Tone: melancholy folk-horror with warmth. Humour comes from the townsfolk, never from the dead.

## The run

Pick one of three save profiles and continue its run or start over. A new run takes a seed (or the date, for the daily
descent), a starting act (Act I is recommended) and the class template. Spend gold in town, take a
bounty, give to the fund, descend by the abbey stair. Each level is entered by a ladder; a rope beside it climbs
straight to town through the old well, which the first climb of a run drains. The well then leads back to the
deepest level reached; the abbey stair always leads to the first. Levels persist for the run. The Warden gates depth 5; its fall sends the clapper down to be carried and hauled up from depth 7; ringing the
bell in the tower is the ending beat, after which play continues and vows become available. Death ends the run
and writes a record. Everything is real time; only the Esc menu pauses.

## Rules for changes

- **Headless logic.** `Game::update` takes an `Input`; `game.rs`, `map.rs`, `fov.rs` and `townsfolk.rs` never call
  macroquad input, window or drawing code. Game logic asks for sounds by pushing to `Game::sounds`.
- **Content is data.** A creature, theme, prop, haunt, curio, lamp oil, class, vow, restoration, bounty or floor's duty is a row in a
  table; add the row and run `cargo test content`. Do not match on a particular creature, theme or prop in
  `game.rs`, `map.rs` or `render.rs`: give the definition a field for what differs.
- **Saves and profile.** Saves store content ids, never handle numbers. A new field on a saved type needs
  `#[serde(default)]`; bump `save::VERSION` or `profile::VERSION` only when old data would load wrongly.
- **Carry-over is never power.** The profile holds records, unlocks and repairs. A restoration opens variety
  (a curio, a bounty), not strength.
- **Plan ahead, then let the rules play.** What varies between runs is decided before a floor is laid out, as a plan
  made only of things the game's tables hold, a pure function of the seed (or a written script) and the depth. A
  language model may write a plan; it never steers a fight, sets a number, or is waited on, and the dice fill in for
  it. The floor is then made to have the places its plan needs. Creatures follow a few simple rules each, and fights emerge from how those rules meet.
- **Every mechanic gets a test.** `duel()` stages a fight; the soak test plays random input over many seeds.
- **Rules decide, words perform.** `deeds.rs` works out what is true of the last trip and who speaks of it, with what
  gesture; a line only words it. A line may take in two things at once, or one particular creature, ware or find,
  and is dealt only when all of it is so. Town talk never holds the player up, changes a price or a reward, or rolls a die
  the game uses. Any other source of lines must keep to the same slot (`Hearsay::deal`).
- **A curse is a bargain.** Most curios bend a rule for free and can be put down. The cursed few give plain
  strength for a standing cost, say so before they are taken, and stay for the run.
- **A duty is offered, never a gate.** The first floors ask one thing each of the lamplighter. Doing it pays and shows
  the way down; the stair is open either way.
- **Canon first.** Read `resources/lore.md` before writing text; update it in the same PR when canon changes;
  never resolve its Open threads without the owner.
- **One look.** New art follows [art-style.md](art-style.md), in every act.
- **Original compositions, text and art.** What they are made from may be third-party if it is public domain, or under an attribution
  or copyleft licence that permits commercial use, and is credited (`assets/music/CREDITS.md`, `assets/sounds/CREDITS.md`; see LICENSE).
- **Pull requests** land on `main` in ascending number order after the local checks in CLAUDE.md pass.

## Where each system lives

| System | Module | Constants and tables to read |
| --- | --- | --- |
| Simulation, combat, AI, shop, braziers, flare | `src/game.rs` | `FLARE_COOLDOWN`, `QUEASY_TIME`, `POTION_HEAL_CAP`, `POTION_CAP`, `PUNISH`, `MONSTER_CAP`, `CLOSET_PACK_BASE`, `WARES` |
| Creatures, themes, props, haunts, quest, town | `src/content/` | `monsters::MONSTERS`, `themes::THEMES` and `BANDS`, `props`, `haunts`, `quest::QUEST`, `town::TOWN` |
| The night's plan: what shape each floor takes and which encounters it holds | `src/night.rs`, `src/content/nights.rs` | `Scheme`, `NIGHTS`, `Script`, `Night::brief` |
| How those encounters are laid out and play out | `src/packs.rs` | `Role`, `sizes`, `CALL_TIME`, `RIVAL_BLOW` |
| A floor's duty: what the lamplighter is there to do on it, and the walking dead man | `src/duty.rs`, `src/content/duties.rs` | `DUTIES`, `Charge`, `Restless`, `KNOWN`, `ASTRAY` |
| The bell's clapper: carried down to the old well's foot and hauled up | `src/clapper.rs` | `Clapper`, `WELL_DEPTH`, `HAUL_SECS` |
| The shapes of floors, and the places on them that things can be set in | `src/ground.rs`, `src/content/shapes.rs` | `SHAPES`, `Outline`, `ThemeDef::shapes`, `Want`, `Place` |
| Level and town generation | `src/map.rs` | `MAP_W`, `MAP_H`, theme layout specs |
| What the town says of your last trip, and what you are known for | `src/deeds.rs`, `src/content/hearsay.rs` | `Fact`, `Marks`, `DECK`, `MAX_LINE` |
| Gear tiers and shop stock, townsfolk, dialogue | `src/townsfolk.rs` | `GEAR`, `POTION_PRICE`, `WARDEN_DISCOUNT` |
| Classes, curios, vows | `src/class.rs`, `src/curio.rs`, `src/vow.rs` | `class::ALL`, `curio::ALL`, `MAX_CARRIED`, `CURSED_SHARE` |
| Lamp oils (what the flare does) and chests | `src/oil.rs`; `open_chest` in `src/game.rs`; `chest` in `src/map.rs` | `oil::ALL`, `CHEST_FINDS`, `CHEST_CHANCE` |
| Bounties and Hollowmere's restorations | `src/bounty.rs`, `src/restore.rs` | `bounty::Task`, `restore::ALL` |
| Profile, daily seed, history | `src/profile.rs` | `Profile`, `VERSION` |
| Bestiary and torn pages; hints and feats; journal | `src/records.rs`, `src/notebook.rs`, `src/journal.rs` | `notebook::HINTS`, `journal::sections` |
| Saves | `src/save.rs` | `VERSION` |
| Options kept between launches | `src/settings_file.rs` | `menu::Settings`, `scene::VIEW_FLAGS` |
| The three save profiles; starting acts | `src/slots.rs`, `src/start.rs` | `slots::COUNT`, `start::ALL` |
| Drawing, lens, ambient motion | `src/render.rs`, `src/post.rs`, `src/ambient.rs` | per-theme `motion`, palette |
| How figures, hangings and landmarks are modelled from their sprites | `src/sculpt.rs`, `src/figure.rs` | `SCULPTS` |
| Doors: frame and leaf, shut and open | `src/door.rs` | block sizes, `SWING` |
| Stone and ground: panels and how the lamp lights them | `src/masonry.rs` | `Panel` constants |
| The stair down, built as steps cut into the ground | `sink_stair` in `src/map.rs`; `draw_stair` in `src/render.rs` | `Flight::of`, `KERB` |
| Tileset, gear art, voxel props | `src/tileset.rs`, `src/voxel.rs` | `COUNT`, `GEAR_TIERS`, `WEAPON_ART`, `ARMOR_ART` |
| Menus, dialogue windows, gamepad | `src/menu.rs`, `src/talk.rs`, `src/gamepad.rs` | |
| Sound | `src/sounds.rs`, `src/audio.rs`, `src/sound_file.rs`; prompts in `resources/audio.md` | `Sfx`, `Ambience` |
| Music | `src/content/scores.rs`, `src/conductor.rs` (headless), `src/music.rs`, `tools/compose/`; `Game::mood` | a theme's `score`, `ScoreDef`, `Stem`, `pieces.py` |
| Scripted scenes and batch runs | `src/scene.rs`, `src/loadout.rs`, `src/batch.rs` | flags in `scene::build`; `scene::Goal` |
| Driving a run from outside, and judging many | `src/serve.rs`, `eval/` | `Request`, `Game::moment`; `framework.js`, `rubric.md` |
| Balance bot and checkpoints | `src/bot.rs`, `src/balance.rs`, `src/checkpoint.rs` | `bot::Style`, `Policy`; the gate tests; `checkpoint::ALL` |
| Development launcher | `src/bin/dev/` | `launch::SCENES` |

## Balance direction

The curve is checked by a bot that plays whole runs in several styles (dive, explore, clear, clear-all, and a
skilled variant that sidesteps wound-up blows). Its gates assert the ordering dive < explore < clear-all and that
every style dies in the caverns. It underrates a human (it times no swings, and lights braziers only where that is the floor's duty), so its numbers
are a floor. `--kit NAME` starts a character as a typical run would arrive at a depth, for testing late
content without playing there; the rows are measured from the bot and a test fails when they drift.

## Not built, and open

Proposals and open questions are kept in the Master Design Document under "Not built yet" and "Long-term
direction and open questions", so this file does not go stale: the Act II proposal (the Smoulder, hub Lowmere), the
Cinderstrand second-adventure module, more classes, and the owner's open lore threads.
