# Rusty Rogues

A small real-time roguelike prototype built on [macroquad](https://macroquad.rs).

- **Real-time, grid-based**: every creature acts on its own cooldown; nothing waits for your turn.
- **Hollowmere**: the starting town, with six townsfolk whose dialogue changes as you
  progress (they keep to their spots, so they're easy to find), passers-by and Pell's sheep
  going about their business, and Mara's shop with tiered weapons and armor (15% off once the Warden falls); what you buy shows on the lamplighter, a sword slung at the back and a jerkin, mail or plate over the cloak, in the walk cycle, while drinking and on the class screen.
  The buildings have furnished interiors: shelves and a counter in the shop, a hearth, tables and a bar
  with Bram behind it in the tavern, The Hollow Mere, beds and hearths in the homes, and pews and an altar
  in the abbey's nave. Furniture is made of voxels and stops you walking through it. The ruined abbey's stair leads
  down. On every dungeon level a ladder climbs to the level above, and a rope beside it
  climbs straight back to town, coming up through the old well. The well stands full until the first climb of a
  run throws the water out of it; from then on it leads back down to the deepest level reached, while the abbey
  stair always leads to depth 1.
- **A town that notices**: come home nearly dead, unhurt, laden with gold or with a floor's braziers lit, and people
  call out about it as you pass, without stopping you, or say so when you talk to them. They notice what you hunted,
  bought, found or mended too, and often two things at once. Do a thing often enough in a
  run and they know you for it.
- **Hask's bounties**: ask Captain Hask for work and he posts one job for the next trip down:
  clear the pack out of a closet or light every brazier on the deepest level you've reached (he never sends you back above it), or reach a new depth and
  come back without drinking a potion. He pays in gold when you're back and have told him, and the hard jobs (a closet on depth 3 or deeper, a dry trip to depth 4 or deeper) come with a curio from the old watch's stores. Mending the
  road lanterns and the tower stair adds a scouting trip and a trip back unhurt to his board.
- **Relight Hollowmere**: the town starts in ruin, and Brother Edric keeps a fund for mending it.
  Give gold, a little at a time, to relight the lanterns along the north road, mend the well's winch,
  rehang the abbey's banners and repair the bell tower's stair; each shows in the town as soon as
  it is paid for. What is given is kept in the profile, so it outlives the run: dying costs the gold
  you carry, never what Hollowmere has been given. Restorations unlock variety (a new curio from the winch
  and from the banners, a new bounty from the lanterns and from the stair; new finds for
  later runs and new things for the villagers to say), never power.
- **Generated levels**: rooms-and-corridors crypts down to depth 5 (corridors join or cross
  rather than run side by side, and rooms are furnished by theme: grave slabs, shrines,
  cobwebs, skull shelves), then cellular-automata caves below. Rooms and cave lairs are dressed as
  the haunts of the things that live there (nests and sacks for rats, ooze and urns for slimes,
  gilt cups and coin for goblins, headstones and bone heaps for the dead, stalagmites for bats,
  boulders for crawlers), and their keepers turn up there more often than not, but not always.
  Now and then a pack lies in wait in a walled-up monster closet, often with its own dressing: dust sifts from the wall and something stirs behind it, and if you pass close by the whole wall comes down and they are all out at once; and now and then a cracked wall hides a small cache: three blows break it open onto gold, or a curio, while other cracked walls close off short cuts across the floor, and a foe knocked into one brings it down. Some crypt rooms are shut behind doors, which block the way and
  the view until opened; about one monster in five is a patroller that walks the halls,
  opens doors and shuts them behind it, and grows wary of any door you leave standing open. Each band of depths has its own layout and palette, getting darker and less
  welcoming on the way down: the pillared Undercroft (1), Crypt (2-3), Ossuary (4-5), Caverns
  (6), Drowned Caves (7) and Black Hollows (8+). Reaching the caverns opens Hollowmere's old
  well as a second way down, straight to them. Each level opens with a
  sign painted into the surrounding darkness.
- **Persistent levels**: each level is generated once per run and kept, so going back finds
  it as you left it: the same layout, the dead still dead, wounds unhealed and loot where it
  fell. Only the Warden recovers, returning to its post while you're away.
- **Blows you can feel**: every hit holds the game still for a few frames (50 ms, 90 on a crit,
  120 on a kill), flashes the struck figure white and then red, lunges the attacker and squashes
  the target, and kills burst apart by kind (bone shards, ichor, fur, grit). What died leaves
  marks on the floor that stay with the level. Hitstop and the slow death follow the Screen
  shake option. Monsters draw back, brighten and glint before every strike, so it can be read
  and sidestepped. When the lamplighter dies the world slows for half a second and the lamp
  gutters out before the death card.
- **Tileset graphics**: a 16x16 pixel-art sheet generated on first run and cached.
- **Miniature look**: a tilt-shift lens keeps a band around you sharp and blurs towards the top
  and bottom of the screen, the ground tilts slightly away as if seen from an angle, bright
  light glows, and figures, trees and walls cast shadows, so the dungeon reads like a model on
  a table. Walls are carved stone that the lamp picks out block by block, tall at the back of a room and cut low
  at the front; people, monsters and trees are solid figures modelled from their pixel art; candles, bones, chests
  and the like are small voxel models; and mist drifts in the dark beyond the lamp.
  Turn the lens off in Esc → Options → Tilt-shift.
- **Ambient motion**: dust glints in the lamp's light, caverns drip and ring the floor, a bat
  now and then crosses the edge of the light, chimneys smoke in Hollowmere and moths circle its
  lights. It is all cosmetic; Esc → Options → Ambient motion turns it off. Esc → Options →
  Outlines adds a dark one-pixel outline round creatures and people, for busy floors. Esc → Options →
  Text size (normal, large, huge) scales the interface.
- **Lamp flare and knockback**: press F to raise the lamp in a burst of light that throws
  everything next to you back a step, staggers it and breaks any blow it was winding up (14 s
  to recover, shown as a ring on the HUD). Every shove, from the flare or a crit or a punished
  whiff, has consequences where it lands: a wall costs the monster 2 damage and a longer
  stagger, another monster is staggered along with it, and water slows it for 2 s. The Warden
  gives no ground, and the flare dazzles its chain cast away but not its cleave.
- **Floors with a shape of their own**: long galleries, rings, twin wings, warrens, gorges and black meres. No two floors running
  are laid out alike, and each is made to suit the fights planned for it.
- **Nights**: each run is one of seven kinds of night, and no two hold the same fights in the same order.
  Rival packs brawl with each other as you come near, a lookout calls a second pack unless you stop it
  in time, a bloodied pack sends a runner for help, and sleepers guard gold until something wakes them.
  They act on each other too: a brawl can wake sleepers, and a runner fetches whoever is nearest.
- **Chests and lamp oils**: about two levels in five hold a chest, off the straight way and for choice
  in a goblin's hoard. Walk into it to open it, for gold, a curio or, rarely, a lamp oil. An oil
  changes what the flare does until you find another: ember sets what it drives back alight, frost
  freezes foes two tiles out, storm throws lightning from foe to foe, and grave marks foes to burst
  when slain. The lamp holds one; step on a second to swap.
- **The Warden**: a boss standing over the stair at depth 5, the last of the crypts. It casts its
  chain to drag you in from afar and, up close, heaves it back to cleave the three tiles in front
  of it; step out of the reddened tiles to dodge either. When it is laid to rest the
  clapper of the abbey's silent bell goes down the stair.
- **The clapper**: carry it in both arms (slow, no blows, no flare; Space sets it down, on a foe it hits
  very hard, and beside a stream on depth 6 it rolls in and washes down) to the old well's foot on depth
  7, hitch it and hold the rock for about 50 seconds while the town hauls, clearing gloamwings off the
  rope. Then climb the town's bell tower and ring the great bell, for the run's ending beat: Act I is finished. The stair below the well stays flooded until the bell has
  rung once on your save profile; after that the depths go on without end.
- **Electric eels**: nearly every lake in the caverns (depths 6-8) hides one, and about one lake
  in five deeper down. It patrols unseen under the water, stalks you along the shore and bursts out
  when you wade in or come close. It bites anyone at the water's edge, and every few seconds
  charges a shock: the water lights up for a second, then the whole of a small lake (or the stretch
  of a big one around the eel) jolts anyone still wading in it. Get out of the lit water in time and
  the shock fizzles, leaving the eel open to a blow. Dry ground is never shocked.
- **A calling for each run**: New Run opens a class screen with an overview of the class and
  what it starts with. The lamplighter, a generalist, is the only one for now.
- **Three save profiles**: the title screen shows three, each with its own suspended run, history, records,
  feats and town repairs. Continue picks up the run; Restart begins a new one and keeps the rest; Copy and Delete
  sit small beneath, and ask before anything is lost. The game opens on the profile played last. A save from
  before there were profiles is the first one.
- **Starting act**: a new game can choose the act it begins in. Act I is the recommended start and, for now, the only
  one ready to play.
- **Runs carry over**: the game opens on a title screen. Esc → Save & Quit (or just closing
  the window) suspends the run, which also saves itself whenever you arrive somewhere new; next
  time it waits beneath the title screen, ready to continue. Death ends it for good: the save is
  deleted, and Esc brings up the title screen over the fallen run to start a new one.
- **Daily descent and run history**: the title screen's Daily Descent seeds the run from the
  date (UTC), so everyone who plays that day gets the same dungeon, with results kept on your
  machine only. Run History lists past runs with their depth, level, time and how they ended
  ("Slain by a rat on depth 12"), plus the best depth. Both live in a small profile file beside
  the save, which death doesn't delete; what carries over is records and variety, never power.
- **Vows**: once the great bell has been rung, the class screen offers vows, optional handicaps
  sworn before a run: *Dry Flask* (Mara's shop sells no potions) and *Waking Chain* (the Warden
  is roused the moment you reach its floor). A run's history line shows the vows it was played under.
- **Duties**: the first floors each ask something of you. On depth 1, light every brazier; each one
  lit marks the next on your map. On depth 2 a dead man
  has got up: let him follow your lamp to the niche with his name over it, then kneel and say the
  prayer. A blow only lays him down for a while. Doing a duty pays, and marks the way down; you may
  also walk past it. On depth 3 half the floor is flooded until you
  turn its two iron wheels. Each duty you leave undone puts another of the dead beside the Warden, and a
  badly hurt Warden puts its chain through the pillars. After your first bell, floors 2 to 4 may trade duties or ask for a later one (sealing a niche, or lighting
  every brazier before the first burns out). On depth 4 the stair is barred: fetch the Warden's key from the far end and get
  back while the bone heaps rise, or beat the bars open, waking one with every blow.
- **Braziers**: two to four cold braziers stand against the walls of each level's rooms or nooks,
  mostly off the straight way to the stair. Stand beside one and press Space to kneel and light it;
  a blow breaks the kneel. Lit braziers stay lit, glow on the minimap and light their room, and
  skeletons in their light take one more damage from every blow. Light every one on a level and the
  stair down shows on the map and you recover a little health.
- **Light you can see**: shrine candles, lit braziers, pale mushrooms and the Hollows' ember cracks
  cast coloured pools of their own, and as health runs low the lamp gutters and cools towards blue.
- **Ember cracks**: in the Black Hollows, some cracks in the floor glow dully, brighten and blink as a
  warning, then flare and burn whoever stands on them, you and the monsters alike. The flares keep a
  rhythm you can learn; monsters will not step onto a crack about to flare.
- **Edric's records**: a bestiary in Brother Edric's voice, kept across runs in the profile and
  reached from the title screen or Esc menu. A creature's first kill adds its entry, ten kills
  write down its numbers, and a hundred add a further line (the wardens' own note where they
  knew the creature, Edric's margin where they didn't). Torn pages of the wardens' records lie in
  the middle of some shrines on the crypt levels and are copied into the records once found.
- **Trinkets page**: press T (or Esc → Trinkets) to read what every curio you carry, have seen lying
  about or have met on an earlier run does, where it lies, and to put one down. A cursed curio is
  stronger but has a cost; it is never picked up without asking, and once taken it stays for the run.
- **Journal, hints and feats**: Esc → Journal states the current objective (find what the Warden
  keeps, take up the clapper, ring the bell) and how the run stands. The first time something
  happens that a newcomer might not know, such as a monster drawing back to strike, a one-line hint
  appears, once, ever. The title screen's Feats lists three: ring the great bell without buying
  armour, clear a monster closet without being struck, and reach depth 10 without drinking a
  potion. Hints seen and feats earned live in the profile.
- Shadowcast field of view with torch lighting, monsters that notice and chase you (and lose the trail at their own pace: rats fast, skeletons slowly), potions (carry up to five; one heals up to 32 and the next waits eight seconds),
  gold, XP and levels, curios (rare trinkets from closets and cracked walls, three carried at a time; a few are cursed), a minimap, and an Esc menu with help, controls and options.

## Run

```bash
cargo run --release
```

On Windows, double-click `play.bat` (or run it from PowerShell) to do the same; arguments pass through, so
`play.bat --seed 7` works. For a desktop icon, right-click `play.bat` → Show more options → Send to → Desktop
(create shortcut). The first build takes a few minutes.

Windows needs Rust's MSVC toolchain (`rustup default stable-x86_64-pc-windows-msvc`, with the Visual Studio
Build Tools installed). The GNU toolchain also works if MinGW-w64 binutils (which provide `dlltool`) are on `PATH`.

### Development launcher

`cargo build --release` also builds `rusty-rogues-dev` (`target/release/rusty-rogues-dev.exe` on Windows), a small
window for developers and testers: pick a kit (a typical character for a point in a run, from `checkpoint::ALL`, so new
kits appear on their own), a scene such as the Warden's hall or a lit brazier, a seed, the lens and outline settings, and
any other flags, then launch the game with them. It stays open and comes back when the game closes. Kit and scene runs
never write your save or profile. On Windows double-click `dev.bat` (builds, then opens the launcher), or point a shortcut
at `rusty-rogues-dev.exe` once built. By default the launcher starts the game through `cargo run --release` so it is never
stale; turn "Build first" off to run the built exe. The regular game has none of these options. `cargo run` still starts the
game itself.

| Key | Action |
| --- | --- |
| WASD / arrows / numpad | Move; walk into a monster to attack, or into a person to talk |
| Q | Drink a healing potion |
| 1 / 2 / 3 | With a full pouch of curios, leave that one behind for the curio underfoot |
| T | Trinkets: what each does, where it lies, and put one down |
| F | Lamp flare: knocks back and staggers everything adjacent (14 s wait) |
| Space / Enter / E | Use stairs, ladder or rope; kneel to light a brazier beside you; take a curio offered |
| + / - or mouse wheel | Zoom |
| M / Tab | Toggle minimap |
| F11 | Toggle fullscreen |
| F12 | Save a screenshot |
| R | New run (after death) |
| Esc | Menu: resume, journal, how to play, controls, options, developer, save & quit (after death: the title screen) |

A gamepad works too, for play and every menu (buttons are named by position, as on an Xbox pad):

| Button | Action |
| --- | --- |
| Left stick / D-pad | Move (eight ways), attack, talk; select and change values in menus |
| A | Use stairs, ladder or rope; choose; new run (after death) |
| B | Back, in menus and conversations |
| X | Drink a healing potion |
| LB / RB | Zoom out / in |
| Back / Select | Toggle minimap |
| Start | Menu (and back out of it) |

Y is held for the lamp flare. On Linux, building needs the udev headers (`libudev-dev`) for the gamepad library.

Command-line flags: `--seed <n>` (seeds a new run), `--save <file>` (keep the save there instead
of the per-user data directory), `--profile <file>` (likewise for the profile; screenshots only read it; either flag names the first save profile's
file, with the others numbered beside it), `--depth <n>` (start n levels down),
`--flat` (start with the tilt-shift lens off), `--outline` (start with figure outlines on), `--export-tileset`, and for development,
`--screenshot <file.png>` (render briefly, save a frame, exit), `--warden` (stand in the Warden's
hall), `--fall <secs>` (lay the Warden to rest and hold the frame that many seconds into its fall;
add `--take` to then pick up the clapper), `--stair` (stand at the head of the stair down), `--closet` (stand before the first walled-up monster closet below, as its pack springs), `--flare` (surround yourself and raise the lamp flare), `--haunt <n>` (stand in the middle of the nth haunt on the level), `--page` (stand near the first torn page lying in a shrine), `--slag <secs>` and `--brood <secs>` (face a slagspitter or hollow-mother in the open, that many seconds after its first lob or egg-sac), `--lake` (stand by the first lake with an eel; add `--shock` to wade in and hold the eel half way through a charge), `--secret [hits]` (stand before the first cracked wall below, struck that many times), `--curios [cursed]` (carry a full pouch of curios, with another underfoot; `cursed` offers a cursed one), `--brazier [lit]` (stand beside the first brazier; `lit` lights them all, `--far` stands a few tiles off), `--night <id or file.json>` (which night the run is; see `src/night.rs`), `--shape <id>` (lay out every floor it suits as a gallery, ring, halls, wings, warren, gorge, chambers, round, mere, ...), `--pack <scheme>` (stand near the first quarrel, horn, errand or sleepers below), `--chest` (stand beside the first chest below), `--oil <name>` (with ember, frost, storm or grave oil in the lamp), `--embers` (stand by an ember crack in the Black Hollows), `--at <x>,<y>` (stand
on that tile), `--belfry` (climb the bell tower), `--time <secs>` (set the clock, to catch a moment of the ambient motion), `--gear <weapon>,<armor>` (wear those shop tiers, 0 to 5), `--drink` (hold a moment into drinking a potion), `--menu <title|resume|copy|delete|class|act|daily|vows|history|feats|journal|trinkets|main|records|pages|help|controls|options|dev>` (`title` as at launch, `resume` with the
run suspended beneath it, `class` for the class screen, `daily` for its daily-descent version; `vows` shows once the
profile has rung the bell), `--die` (end the run where it stands), `--dying <secs>` (hold the death scene that long), `--clash <kind>:<stage>` (a monster beside you at a stage of a fight: hit, kill, windup, glint or remains), `--talk <n>`, `--shop` and `--fund` (Edric's window for giving to the restoration; `--restored <names|all>`, with `lanterns`, `winch`, `banners`, `stair`, shows the town restored that far, for screenshots).
These scene flags, and `--screenshot`, start straight in a new run instead of at the title screen
and leave any saved run alone.

Saves go in `%APPDATA%\Rusty Rogues` on Windows, `~/Library/Application Support/Rusty Rogues` on
macOS, and `$XDG_DATA_HOME/rusty-rogues` (usually `~/.local/share/rusty-rogues`) elsewhere. A save
from an older, incompatible build is discarded with a note on the title screen. The profile
(`profile.json`) sits beside the save; one this build can't read is set aside as
`profile.json.unreadable` rather than deleted. Those two files are the first save profile; the others are
`save-2.json` and `profile-2.json`, `save-3.json` and `profile-3.json`, and `slots.json` notes which was open last.

## Assets

The tileset is generated on first run with a random seed and cached in `cache/tileset.png`.
Later runs reuse it. **Esc → Developer → Regenerate assets & restart** deletes the cache,
rolls a new sheet, and starts a new run.

For hand-made art, run with `--export-tileset` to get `tileset.png` as a template (a single
row of 16x16 cells, in the order of the constants in `src/tileset.rs`). Save your version as
`assets/tileset.png`; it takes precedence over the cache.

## Development

Changes land on `main` through pull requests. Nothing runs on GitHub by
itself, so run the checks locally before pushing:

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

The **CI** workflow runs the same checks on Linux when started by hand from the Actions tab.

Dependabot opens weekly PRs for crate and GitHub Actions updates. `CLAUDE.md` holds the
project conventions for Claude Code sessions.

## Audio

Sound effects and ambient loops load from `assets/sounds/`. They're created with
[ElevenLabs](https://elevenlabs.io) Sound Effects from the prompts in
[resources/audio.md](resources/audio.md), which also gives each file name and duration
setting; `python tools/generate_sounds.py` generates any missing ones through the ElevenLabs
API (it needs `ELEVENLABS_API_KEY` set). Files work exactly as downloaded (WAV at any sample rate, MP3 or Ogg): the game
resamples, trims, levels and loops them itself. Any sound without a file is silent. Volumes
(effects, ambience and music each have their own) are in **Esc → Options**, and **Esc → Developer → Reload sounds** picks up new files
without restarting.

## Music

The soundtrack is original, and played on recordings of real instruments. Each kind of place has a piece in several
sections (`assets/music/`), written in `tools/compose/pieces.py`. A piece plays through as written, then leaves the
place to its own sounds for a while, then comes back in another order. It follows the run without stopping: each
section is recorded in layers that start together, so a tread can come in when something is near, a line drop out when
you're badly hurt (and your heart be heard), and the town's tune find its last note once the bell rings. A fight
is answered at once with music of its own, and the Warden has its own; when it's over, the music breathes out on
the next bar.

To change it, edit the pieces and run `python tools/compose/compose.py` (or name a set, such as `town`, to record only
that; it needs numpy and ffmpeg, and fetches the instruments the first time). To hear it as a run would play it, `MUSIC_OUT=music
cargo test music_demo -- --ignored` writes a few scenes as raw audio (`ffplay -f f32le -ar 44100 -ch_layout stereo FILE`).
[assets/music/CREDITS.md](assets/music/CREDITS.md) credits the recordings.

## Design

[docs/design.md](docs/design.md) states what the game is trying to be, the rules every change is held to,
and which module and constants own each system. Keep it current when a pillar, rule or system changes.

## Writing content

[resources/lore.md](resources/lore.md) is the world bible: setting, people, creatures,
phenomena, open mysteries, and tone rules. Read it before adding dialogue, monsters or items,
and update it when the canon changes.

Creatures, themes, props, the quest and the town are definitions in
[src/content/](src/content/mod.rs), not code: the simulation, generators and renderer read them through
handles and never name a particular creature or theme. A new creature is a row in
`content::monsters::MONSTERS`; a new theme is a row in `content::themes::THEMES` (its layout, how it's furnished,
palette, ambience and signs) plus a place in `BANDS`; a new prop or room dressing is a row in `content::props`; a new haunt is a row in `content::haunts` kept by a creature's `haunt` field and given to rooms or lairs in a theme's `furnish`.
`cargo test content` checks the tables against each other and the rest of the game.

## Layout

| File | Contents |
| --- | --- |
| `src/game.rs` | Game state, real-time simulation, combat, monster AI, town, shop logic |
| `src/night.rs` | The plan of a run's encounters, dealt from the seed or read from a written night |
| `src/packs.rs` | How those encounters are laid out, and the rules their creatures follow |
| `src/duty.rs` | What each of the first floors asks of you (`src/content/duties.rs`), and the walking dead man |
| `src/ground.rs` | Rooms and caves arranged to a shape (`src/content/shapes.rs`), and the places that leaves |
| `src/map.rs` | Tiles, and the generators that build the town, rooms-and-corridors levels and caves from the definitions |
| `src/content/` | The content as data: creatures (`monsters`), themes and which depths use them (`themes`), props and room dressings (`props`), the creatures' haunts (`haunts`), the quest (`quest`) and the town layout (`town`) |
| `src/bounty.rs` | Captain Hask's bounties: the tasks, their rewards and his words |
| `src/deeds.rs` | What the town knows of your trips and what you are known for; who remarks on it (lines in `src/content/hearsay.rs`) |
| `src/townsfolk.rs` | Townsfolk, progress-keyed dialogue topics, shop stock |
| `src/lore.rs` | How to Play text, control legend, level signs, Edric's bestiary entries and the torn pages |
| `src/talk.rs` | Dialogue and shop windows |
| `src/gamepad.rs` | Gamepad input through gilrs: sticks, D-pad and buttons, merged into `Input` and the menu keys |
| `src/menu.rs` | Title screen, Esc menu and view settings |
| `src/curio.rs` | Curios as data: rare trinkets that each bend one rule, carried three at a time |
| `src/oil.rs` | Lamp oils as data: what each does to the flare |
| `src/class.rs` | Player classes as data (the lamplighter): overview, starting template and level-up growth |
| `src/save.rs` | Saving and loading a run, and where the save lives |
| `src/settings_file.rs` | The options, kept between launches in `settings.json` |
| `src/slots.rs` | The three save profiles: which files are whose, what the title screen shows of each, copying and deleting |
| `src/start.rs` | Where a run may begin, as data: the starting acts |
| `src/profile.rs` | The profile kept across runs (history, best depth, vows unlocked), the daily seed and date helpers |
| `src/records.rs` | Edric's records: kill tallies, torn pages found, and what each kill unlocks in the bestiary |
| `src/notebook.rs` | Hints shown and feats earned (a profile section), and the events a run reports to it |
| `src/journal.rs` | The journal page's contents: the objective and how the run stands |
| `src/vow.rs` | Vows as data: the handicaps offered once the bell has been rung |
| `src/render.rs` | World and HUD drawing |
| `src/ui.rs` | Heavy, outlined interface text and the Text size scale |
| `src/abilities.rs` | The action bar: icons, key caps and cooldown wedges for the potion and lamp flare |
| `src/ambient.rs` | Cosmetic ambient motion drawn over the world: cavern drips, a passing bat, chimney smoke, moths |
| `src/post.rs` | Tilt-shift lens: blur, tilt, glow, mist and colour applied to the drawn world |
| `src/door.rs` | The solid frame and leaf of a door, shut or open |
| `src/masonry.rs` | The stone, earth and turf of the ground and walls, and the shader that lights them |
| `src/figure.rs` | Models every sprite as a solid voxel figure and draws it |
| `src/sculpt.rs` | How each figure is shaped behind its sprite, as data |
| `src/fov.rs` | Recursive shadowcasting |
| `src/tileset.rs` | Procedural tileset and its cache |
| `src/voxel.rs` | Voxel models for the props on the floor (candles, bones, slabs, rubble, mushrooms), drawn as stacked slices |
| `src/sounds.rs` | Sound catalog: every effect and ambience loop, and its file name |
| `src/audio.rs` | Loads and plays sounds, crossfades ambience |
| `src/sound_file.rs` | Decodes WAV/MP3/Ogg and resamples, trims, levels and loops it for playback |
| `src/content/scores.rs` | Which music each place has, read from `assets/music/music.json` |
| `src/conductor.rs` | Decides what the music does from how the run is going, on the bar |
| `src/music.rs` | Plays the recordings, on a thread of its own |
| `tools/compose/` | The soundtrack as written, and the program that records it |
| `src/bin/dev/` | The development launcher (`rusty-rogues-dev`): window, and `launch.rs` for what it offers and the command line it builds |
| `build.rs` | Windows-GNU link fix (see below) |

`cargo test` covers level connectivity, sign placement, combat, dialogue progression, the
shop's tiers, a headless soak test that plays random inputs across many seeds, and a balance
test (`src/balance.rs`) in which a bot plays whole runs, clearing levels or diving for the stairs.

## Windows (GNU toolchain) note

The MinGW that ships with Rust's `x86_64-pc-windows-gnu` toolchain has no `libimm32.a`,
which miniquad needs. `build.rs` handles this by generating a one-line linker script that
points at the equivalent library bundled with the `winapi` crate. MSVC and other platforms
are unaffected.

## License

Rusty Rogues is licensed in two parts (see [LICENSE](LICENSE)):

- **Code** is under the [MIT License](LICENSE-MIT).
- **Audio** is created with [ElevenLabs](https://elevenlabs.io) on its free plan, which allows
  non-commercial use only; see [assets/sounds/CREDITS.md](assets/sounds/CREDITS.md).
- **Creative content** is under [CC BY-NC-ND 4.0](LICENSE-CONTENT): the setting, story,
  characters, names, dialogue and other in-game text, and pixel art, including where they're
  embedded in source files, plus everything in `resources/`. You can share it unchanged with
  credit for non-commercial use, but not sell it or build new works from it without permission.
