# Rusty Rogues

A real-time roguelike in Rust on macroquad. See README.md for features, controls and file layout.

## Design

`docs/design.md` is the design spec: pillars, rules for changes and a map from each system to its module. Read it
before a change that touches a system, and update it in the same PR when a pillar, a rule or the map changes. It carries no tuning
numbers; those live in the code it names. `docs/art-style.md` holds the rules for anything drawn: read it before adding art.

## Workflow

- `main` only changes through pull requests. Do each task on a branch off `main`
  (e.g. `feat/...`, `fix/...`, `ci/...`) and open a PR when it's ready.
- These checks must pass locally before a push. CI (`.github/workflows/ci.yml`) runs them on Linux only when
  started by hand, to save the account's Actions minutes; don't add push or pull request triggers to it:

  ```
  cargo fmt --check
  cargo clippy --all-targets -- -D warnings
  cargo test
  ```
- PRs land in ascending number order: a session merges its own PR only after every lower-numbered
  open, non-draft PR has merged or closed, after merging `main` in and passing the local checks above.
  CI is not required and local checks are the evidence; nothing waits on or relays other PRs.
  See `.claude/skills/steward/SKILL.md`. `docs/merge-train.md` describes an Actions workflow that would
  automate this; it isn't installed, and it would spend Actions minutes on every PR.

## Code

- Keep game logic headless so it can be tested. `Game::update` takes an `Input` struct rather
  than reading the keyboard, and nothing in `game.rs`, `map.rs`, `fov.rs`, `bot.rs`, `conductor.rs` or `townsfolk.rs`
  may call macroquad input, window or drawing functions. Rendering and UI live in `render.rs`,
  `ambient.rs`, `post.rs`, `masonry.rs`, `door.rs`, `figure.rs`, `menu.rs`, `talk.rs`, `ui.rs`, `abilities.rs` and
  `batch.rs`. `scene.rs` (flags to a ready run, stepping it) is headless too.
- Content is data. Creatures, themes, props, room dressings, the quest and the town are definitions in
  `src/content/` (read its module docs), reached through handles (`Kind`, `Theme`, `Decor`, `Haunt`, `Milestone`).
  Add content by adding a definition and run `cargo test content`; don't match on a particular creature,
  theme or prop in `game.rs`, `map.rs` or `render.rs`: give the definition a field for what differs instead.
  A saved game should store ids (`Kind::id`, `Theme::id`, ...), never handle numbers.
- Add a test for each new mechanic. `src/game.rs` has helpers: `duel()` sets up a fight, and
  the soak test plays random input across many seeds.
- Audio: game logic requests sounds by pushing to `Game::sounds` (`sound()` / `sound_at()`);
  only `audio.rs` and the main loop touch macroquad's audio. A new sound needs an `Sfx` or
  `Ambience` entry in `sounds.rs` and a prompt in `resources/audio.md` (a test enforces this).
  Files are used as downloaded; `sound_file.rs` decodes and cleans them up, so don't ask for
  manual conversion or editing. `tools/generate_sounds.py` generates missing sounds via the
  ElevenLabs API (key in `ELEVENLABS_API_KEY`; never write the key to a file).
- Music is composed in `tools/compose/pieces.py` and recorded on sampled instruments by `compose.py` into `assets/music/`
  (never edit those files or `music.json` by hand). A place's music is a `ScoreDef` in `content::scores` (its theme names it); the
  `conductor.rs` picks sections and stems from `Game::mood`. Any section of a set must be able to follow any other, and `core`
  must stand alone. No synthesized instruments. `cargo test music_demo -- --ignored` writes scenes to `target/music`.
- Ambience is background: a bed that is busy in itself (moving water) gets a lower `Ambience::volume`.
- Adding a tileset cell means appending a constant and bumping `COUNT` in `tileset.rs`. Caches
  and custom sheets of the old size are then ignored and regenerated automatically.
- A townsperson with a conversation has a portrait (`Townsperson::portrait`): paint it in `tools/paint_portraits.py`
  and run that (needs Pillow) to write `assets/portraits/`; don't edit the PNGs by hand.
- A new monster or townsperson needs a row in `SCULPTS` (`src/sculpt.rs`), which says what solid stands behind each region
  of its sprite; a test fails until it has one. `figure.rs` bakes the model. See `docs/art-style.md`.
- Gear shows on the lamplighter: `tileset::geared` picks a pre-composed cell for each weapon and armour
  tier (`WEAPON_ART` and `ARMOR_ART` are drawn over the sprite and its walk frames when the sheet is built).
  A new shop tier needs a row in both, and a test fails until it has them.
- Formatting follows `rustfmt.toml` (120 columns). Hand-laid tables use `#[rustfmt::skip]`.

## Interface text and the action bar

Interface text goes through `render::shadow_text` (`ui::text`): struck twice and ringed in black so the thin font
reads on a small screen. Lay the HUD out in `ui::px(..)` / `ui::scale()` units, since Options > Text size (normal,
large, huge; `--text N` for screenshots) scales it. Menus and dialogue
lay out in their own pixels and `ui::in_menu` magnifies them; `menu.rs` and `talk.rs` must take `screen_width`,
`screen_height`, `mouse_position` and `measure_text` from `ui`, not macroquad. Menu text is `menu::READ`, the size
dialogue is spoken at: make room by widening the panel or cutting words, not by setting type smaller. The action bar (`abilities.rs`) has one slot per key-pressed
ability (potion, lamp flare), drawn from shapes, not tileset cells; a new ability is a `Slot` plus an icon function
there. `SIGN_KEEP_OUT` in `game.rs` lists the HUD's footprint at the large size; update it if the HUD moves.

## Seeing changes

Run the game to render a frame and save it, then view the PNG:

```
cargo run -- --seed 7 [--depth N | --kit NAME | --play SCRIPT [--film DIR [--every N]] | --warden | --fall SECS [--take] | --closet | --duty N [--near] | --well | --flare | --haunt N | --page | --slag SECS | --brood SECS | --brazier [lit] [--far] | --embers | --secret [HITS] | --curios [cursed] | --chest | --belfry | --gear W,A | --drink | --deeds FACT,.. | --at X,Y | --time SECS | --outline | --dark K | --menu PAGE | --die | --dying SECS | --clash KIND:STAGE | --talk N | --shop] [--profile FILE] [--restored all|lanterns,winch,banners,stair | --fund] --screenshot out.png
```

`PAGE` is one of title, resume, copy, delete, class, act, daily, vows, history, journal, trinkets, feats, main, records, pages, help, controls, options or dev (`title` is the launch screen
over a fresh run, `resume` over a suspended one; add `--die` for the death screen's version); `N`
for `--talk` is an index into `townsfolk::ALL`. `--dying SECS` holds the lamplighter's death scene that long
after the killing blow, and `--clash KIND:STAGE` stages a fight (`KIND` a monster's name; `STAGE` one of hit,
kill, windup, glint or remains; see `Game::stage_clash`). Screenshots skip the title screen and never touch
the save.

`--deeds near_death,lit` comes home with the town talking about those `deeds::Fact`s; add `--at X,Y` beside a villager and a short `--play`
to see one call out. A fact about one thing takes it after a colon (`slew:goblin`, `"armed:Steel Sword"`). To add a line, append a
`line`, or a `pair` for two facts at once, to `content::hearsay::DECK` (tests check length, repeats, numbers and names).

## Development launcher

`src/bin/dev/` builds `rusty-rogues-dev`, a window for starting the game from a kit, scene, seed or any flag (`dev.bat`
on Windows). It includes `checkpoint.rs` as a module, so that file must stay free of other game modules (its tests
live in `checkpoint_tests.rs` for that reason), and a new kit appears in the launcher by itself. A new scene flag
that leaves the game running is a row in `launch::SCENES`; a test checks every flag it offers is read in `main.rs` or `scene.rs`.
`cargo run` is the game (`default-run`); the launcher is `cargo run --bin rusty-rogues-dev`.

## Checkpoints

`--kit NAME` starts a typical character for a point in a run (`src/checkpoint.rs`: crypt, warden, caverns, mid, deep,
late, endgame): that depth, level, gear tiers, potions, gold and curios, with the Warden laid to rest below its hall.
Other scene flags act from there (`--kit late --clash skeleton:windup`, `--kit mid --closet`); `--warden` alone uses the
`warden` kit. A kit run never writes the profile, and writes the run only if `--save` names a file. The rows are measured from the
balance bot's median arrival at each depth (`cargo test arrival_profile -- --ignored --nocapture`), and a test fails when
they drift from a played run. When the curve changes, rerun that and update the rows. More reports in `balance.rs`, all
`--ignored --nocapture`: `checkpoint_report` (how far the bot goes from each kit, plain and `SKILLED`, which steps out
of wound-up blows), `depth_curve` (cost and deaths per level), `lever_report` (what each of level, gear and potions
buys at a depth), `matchups` and `crowding`.

## Playing a fight a few beats at a time

A live fight can't be judged by driving the window (a tool call takes seconds, a telegraph lasts a third of one).
`--play "<script>"` feeds the run its inputs at a fixed 60 frames a second instead of reading the keyboard: tokens
like `s:20 sd:30 .:15 q:1`, each some of `wasd` (held for the token) or `q` (potion), `f` (flare), `e` (stairs) (pressed
on its first frame), or `.` for nothing, then the number of frames. The same seed and script always play out the same,
so judge a few beats, add to the script and run again. With `--screenshot` it saves the frame after the last input; with
`--film DIR --every N` it saves a frame every N on the way (under `xvfb-run -a -s "-screen 0 1280x800x24"`; tile them
with ffmpeg). Like `--kit`, it never writes the save or the profile. Example: `--kit warden --warden --play "a:40 .:60"
--film /tmp/w --every 10`.

### Many runs, one process (don't launch the game once per attempt)

Each launch pays for a window, the tileset and the audio (about 5 s, and a pop-up that takes focus on a desktop), so a
sweep over seeds, scripts or dodge timings must not start the game in a loop. Give it one file instead:
`--batch FILE`, a scene per line, each line the flags of one run (`--seed 7 --kit warden --warden --play "a:40 .:60"
--screenshot out/a.png`), added after any flags on the command line, which are defaults for every line (a later flag
wins; `#` lines and blank lines are skipped; no `--seed` means seed 1, not the clock). Every scene restarts in place
from its flags and plays out as a fresh launch would. Two modes (`src/batch.rs`; the flags' meaning is in `src/scene.rs`):

- `--headless` opens no window and loads no art or sound: the frames are simulated as fast as the code goes (a
  scene is milliseconds), `--every N` prints `Game::status` lines, and each scene ends with a `RESULT` line (alive or
  dead by what, depth, level, status). Use it for anything that only needs numbers; `--screenshot`/`--film` are skipped.
  Without `--batch` it plays the command line's one scene. The exit status counts the scenes that couldn't be set up.
- Without `--headless`, `--batch` shares one window: frames between captures are only simulated, and drawn when a
  `--screenshot PATH` or a `--film DIR --every N` frame is wanted, so captures are the only cost. (Ambient motes drift on
  drawn frames, so a batch screenshot matches a single launch except for those.) `--menu` pages aren't batch scenes.

A scene can state its goal and setup instead of reaching it by play. Already there: `--seed`, `--depth`, `--kit`, `--gear W,A`,
`--at X,Y` (start tile; an error if not open ground), `--restored all|names` (the town's state), and the staging flags
(`--warden`, `--closet`, `--clash KIND:STAGE`, ...). Added in `scene::build` / `src/loadout.rs`:

- Who: `--class ID`, `--level N` (full health at that level's strength), `--hp N|N%`, `--potions N`, `--gold N`,
  `--carry curio,curio` (the whole pouch; `wick-ash`, `rat-bone-charm`, ...), `--milestone bell_rung,warden_laid_to_rest`.
  They work in an ordinary launch too, which then never writes the profile (`scene::SETUP_FLAGS`).
  They adjust `--kit`, so `--kit mid --level 9 --hp 50%` is the mid kit, stronger and hurt.
- Who else: `--clear` (empty the level), `--spawn KIND[*COUNT][@DX,DY]` (repeatable; set down nearest that offset from the
  lamplighter, three paces east if none; monster ids as in `src/content/monsters.rs`), `--unaware` (they haven't noticed the lamplighter yet).
  Both act wherever the lamplighter stands after `--at`, `--depth`, `--kit` and the staging flags.
- What for: `--until dead|clear|boss|duty|depth:N|level:N` ends the scene when it is so (or when the lamplighter dies, or
  at `--hold` frames, a minute by default with a goal), and the `RESULT` line says whether it was reached and how many
  frames it took. A bad flag fails that scene with a message, the rest of the batch runs.

- Who plays: a fixed `--play` script, or `--bot clear|clear-all|explore|dive` (add `:skilled` to have it read telegraphs):
  the balance bot (`src/bot.rs`) decides its own inputs from wherever the setup leaves it, until it dies, reaches the
  `--until` goal or runs out of `--hold` frames (ten minutes by default). It shops in place on each stair down. One run says
  little; put a line per seed in the batch. In an ordinary launch `--bot` plays in the window, to watch.
  `balance.rs` steps the same bot 30 times a second and a scene 60, so their runs differ in detail.

New scene flags go in `scene::build` so all three paths read them; a scene that needs the interactive loop is an error
in `batch::set_up`.

### Driving and judging runs (`eval/`)

`--serve` (`src/serve.rs`) plays a run a request at a time over JSON lines: step, save, go back, take the controls, hand them to a
bot. A run goes on from its save exactly as it would have; `Game::moment` holds what an ordinary save leaves out, so a new
`#[serde(skip)]` field that changes how a run plays belongs there too (a test fails if one is missed). `--from FILE` starts a scene from such a save.

`eval/` is this game's own evaluation framework on top of it: `cargo build --release`, then `node eval/run.js` lists what it does (batches
of bot runs, before and after comparisons, taking over any moment, pictures, a dossier for a judge). `eval/framework.js` and `eval/rubric.md`
are this game's; `eval/kit/` is a copy of Fun Lab's kit, a recommendation:
change or drop parts where this game needs something else (a changed copy is never written over). After changing the framework or the
kit, play the earlier build again before comparing batches. A rule marked `proposed` is a question for the owner.

## Classes

A class is an entry in `class::ALL` (`src/class.rs`): plain data holding its overview, kit, traits and
starting template. `Game::with_class` applies the template and the class screen in `menu.rs` reads the
same fields, so a new class needs no code beyond its entry (and art if it has its own sprite).

## Curios

A curio is an entry in `curio::ALL` (`src/curio.rs`) keyed by a `CurioId`; its rule is applied where
game logic asks `Game::has_curio`. Anything that hands curios out (closets, cracked-wall caches,
bounties) draws from `Game::roll_curio` with its own `Rng`, so none turns up twice in a run. A curio
whose rule needs a mechanic that hasn't landed is `live: false` and stays out of the pool.
A cursed curio states its cost in `curse`: it is offered rather than picked up, can't be dropped or
swapped out, and is rolled at `curio::CURSED_SHARE` (Hask's rewards are never cursed). The trinkets page (T)
lists `Game::known_curios`; what has been met on any run is kept in `Records::curios`.

## Closets

A monster closet (`map::closet`) is cut open, furnished with the rest of the level, then walled up (`map::wall_up`)
as a `map::Ambush`: plain wall until the lamplighter passes within `AMBUSH_REACH` steps, when `Game::spring_ambush` takes
the whole false wall down and rouses all of the pack. Until then what's inside can't be reached: `Map::walled_up(p)` says so. A
theme's stash (the Undercroft's larder) is not walled up: it is a guarded room, open on purpose.

## Nights and packs

Every run is a night (`content::nights`), drawn from its seed: it leans which encounters (`night::Scheme`: quarrel, horn, errand,
sleepers) each floor holds. `Night::beats(seed, depth)` is a pure function, so a daily descent is the same for everyone; keep it
so, and keep it blind to how the player is doing. `packs.rs` (a child of `game.rs`) casts them from the level's own roaming
monsters, never extras, and holds the rules their `Role`s follow. Sleepers wake to `Game::noise`: call it for anything loud.
A night can be written instead: a JSON `night::Script` (example: `resources/nights/rat-war.json`), which `Script::parse` checks
against the game's tables, for a person or a language model to write. `--night ID|FILE.json` plays one, `--pack SCHEME` stands near
the first such encounter, and `cargo test night_report -- --ignored --nocapture` measures how far the bot gets on each night.

## Shapes and places

A floor's rooms or caves are arranged to a `content::shapes` row (gallery, ring, wings, gorge, mere, ...); `ThemeDef::shapes` says which
suit a theme. `Night::shape(seed, depth)` plans it, never the last floor's again, and `Night::brief` adds the places the floor's encounters
need (`Scheme::wants`). `ground.rs` (a child of `map.rs`) makes floors until one has them, and `survey` records every roomy
part as a `map::Place` in `Map::places`: ways in, on a circuit or not, whether the way down must cross it, steps from the ladder. To set
something on a floor (an encounter, a goal), ask `Place::suits(Want)` rather than searching tiles, and add a `Want` if none fits.
Within a shape no two rooms are cut alike: `RoomsSpec::outlines` weighs a `shapes::Outline` for each (joined halls, round, canted,
fallen in, square), so `Map::rooms` holds the rectangle a room takes up and not all of it is floor: only its middle always is. Check `tile` before
using a spot, and use `map::tucked` for its corners. Dressings are dealt like a deck (`furnish`), never none. No room may stand empty: `Game::quiet_rooms` lists
those with nothing in them and the floor's gold and potions go there first (a test holds it to one in twenty; `cargo test dull_report` counts).
`map::short_ways` cracks walls between parts of a floor a long walk apart: a `Secret` with no `cache`, opened by blows or by a foe knocked into it.
`--shape ID` lays out every floor it suits that way; a script's `"shapes": {"1": "ring"}` does it for one. To look and measure, all
`-- --ignored --nocapture`: `cargo test floor_plans` (drawn in letters, `SHAPE=ring` for one), `shape_report` (steps, arenas, nooks),
`shape_depths` (how far the bot gets on each).

## Duties

A floor's duty is a row in `content::duties` (depth, task, gold, words): light the braziers on 1, lead the walking dead man
to his niche on 2, turn the two sluice wheels on 3, take the Warden's key on 4 (its stair is barred until then, or until beaten open). `src/duty.rs` (a child of `game.rs`) lays it when the floor is made, from an `Rng` of its own, and keeps it in
`Map::charge`; `Game::duty_standing` is what the HUD and the journal show. A row with `depth: 0` is a later duty, drawn by `Duty::drawn` once the bell has rung (`Game::veteran`).
It pays once and shows the way down, and never bars the
stair. One left undone when the stair is taken (`Game::left_undone`) posts its `guard` in the Warden's hall. A creature with `Traits::restless` lies down when felled and gets up again until it is laid to rest: it is not counted
as a foe to clear. `--duty N` starts at the floor's duty (`--near` for the end of it), `--until duty` ends a scene when it is done.

The bell's clapper (`src/clapper.rs`, a child of `game.rs`) falls from the Warden to depth 6, is carried
(`Game::hands_full`) to `Map::shaft` on depth 7 and hauled up; `BellClapperFound` means the town has it. `--well` starts there.

## Chests and lamp oils

A chest is a prop whose `PropDef::opens` names what it becomes; `map::chest` stands at most one on a level and
`Game::open_chest` rolls its find from the seed and the spot. A lamp oil is an entry in `oil::ALL` (`src/oil.rs`) whose
`Effect` is carried out by `Game::flare`; `--oil NAME` starts a scene with one, and `cargo test oil_report -- --ignored
--nocapture` measures what each is worth to the bot.

## Saves

`Game` derives serde and is saved whole as JSON (`src/save.rs`); fleeting fields are
`#[serde(skip)]`. A new field on a saved type needs `#[serde(default)]` or old saves are
discarded on load, and a change that would load wrongly rather than fail needs `save::VERSION`
bumped.

## Settings

`menu::Settings` is saved whole to `settings.json` beside the saves (`src/settings_file.rs`), one for the installation
rather than one per profile, whenever it changes. A new option needs only its field and a default. Screenshots and
batches don't read it, and a launch with a view flag (`scene::VIEW_FLAGS`) doesn't write it.

## Save profiles and starting acts

The title screen offers `slots::COUNT` profiles (`src/slots.rs`), each a save and a profile file of its own; the first uses
the original file names, so never rename those. The profile whose card is selected is the one open: the main loop holds its
run and `Profile`, and `menu` only asks for a change through an `Action`. Look at a profile that isn't open with `peek`,
which leaves unreadable files alone (`load` clears them away).
A place a run may begin is a row in `start::ALL` (`src/start.rs`); one that can't be played yet is `ready: false`. Saves
and the history keep its id, and `Game::restart_with` is where a new one sets the run up.

## Profile

What a player keeps across runs lives in `src/profile.rs`: one versioned JSON file beside the save
that death doesn't delete (run history, best depth, whether the bell has been rung, the vows last
sworn). Add a section as a field on `Profile` with a type that derives `Default`; every field falls
back to its default when missing, so old files load without a migration. Bump `profile::VERSION`
only when an old file would load wrongly; a newer-version file is set aside, never overwritten.
Carry-over is records and variety (unlocks), never power. The main loop owns the file and passes
`&Profile` to the menus; game logic stays headless and builds records (`Game::run_record`) for the
loop to store. A screenshot reads a profile (`--profile FILE`) but never writes one.

Hollowmere's restorations (`src/restore.rs`) are the example of a section: `Profile::fund` holds gold
given per restoration, `Game::fund` mirrors it (not saved with the run) and sets `fund_changed` for
the loop to write. A system that unlocks something for later runs gates it on `Game::restored(r)`.
A new piece is a row in `restore::ALL` (and its `Restoration` variant, art and `remarks` lines).

## Content

- `resources/lore.md` is the canon: read it before writing dialogue, monsters, items or
  levels, and update it in the same PR when the canon changes. Don't resolve its "Open" threads
  without the user's direction.
- Player-facing text lives in `src/lore.rs` (help text, controls, level signs, the Warden quest's
  log lines and banners) and `src/townsfolk.rs` (dialogue topics and shop stock); definitions in
  `src/content/` point at them.
- Licensing (see LICENSE): code is MIT; creative content (setting, story, characters, names,
  in-game text, pixel art, `resources/`) is CC BY-NC-ND 4.0, even inside source files. Write
  original content only: compositions, text and art are the game's own. Third-party material to make them from (such as
  the recorded notes the music is played on) is fine if it is public domain, or under an attribution or copyleft
  licence that permits commercial use; credit it beside the files and in `lore::CREDITS`. AI-generated audio
  in `assets/sounds/` is made with ElevenLabs on its free plan
  (non-commercial, attribution to elevenlabs.io required). Each file there must be listed in
  `assets/sounds/CREDITS.md`, and the in-game credit (`lore::CREDITS`) must stay.
