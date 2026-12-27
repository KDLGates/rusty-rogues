# Audio prompt sheet

Every sound in the game, with a prompt for generating it in **ElevenLabs Sound Effects**
(free plan). The game loads sounds from `assets/sounds/` by the file names below; any that
are missing are silent. The catalog lives in `src/sounds.rs`, and a test checks that every
sound there has an entry here.

## Files: no conversion needed

Drop files into `assets/sounds/` exactly as downloaded, renamed to the file names below.
The game accepts **WAV** (any sample rate or bit depth), **MP3** and **Ogg Vorbis**, mono or
stereo. On load it resamples to 44.1 kHz, trims silence from the start and end of effects,
evens out peak levels, and crossfades loop seams (`src/sound_file.rs`). There's no need to
trim, normalize or convert anything by hand.

**Takes:** sounds marked "takes" sound better with variety. Save two or three of the
variations ElevenLabs gives you as `name_1.wav`, `name_2.wav`, and so on; the game picks one
at random each time. A single `name.wav` also works.

After adding files, use **Esc → Developer → Reload sounds** to hear them without
restarting. Record every file in `assets/sounds/CREDITS.md`.

## Generating with ElevenLabs

### Automatically, with the API

`tools/generate_sounds.py` generates every missing sound from the tables below in one go
(Python 3, no extra packages). It needs an ElevenLabs API key in the `ELEVENLABS_API_KEY`
environment variable.

```
python tools/generate_sounds.py --dry-run          # list what's missing and estimate credits
python tools/generate_sounds.py                    # generate it
python tools/generate_sounds.py --only hit --force # regenerate a sound you don't like
```

It saves MP3s (with the ambience in loop mode), skips files that already exist, and logs each
new file in `assets/sounds/CREDITS.md`. The first full run, 35 files including takes, used
870 of the free plan's 10,000 monthly credits. The API returns one variation per request, so
listen in game and regenerate any sound you don't like with `--only`.

### By hand, on the website

Open **Sound Effects** in the ElevenLabs app (under Playground in the sidebar), then for each
sound:

1. Paste the prompt from the tables below.
2. Turn off automatic duration and set the **Duration** listed. A set duration costs
   40 credits a second, versus 200 for an automatic one, so short sounds are much cheaper.
3. For the **ambience** tracks, also turn on **Loop**.
4. Generate. Each generation gives you **four variations**; pick the best (or two or three,
   for takes).
5. Download from your History: **WAV** for effects, **MP3** for the ambience loops (looping
   sounds download as MP3 only).

**Budget:** the free plan has 10,000 credits a month. At the durations below, one pass over
all 28 effects costs about 1,150 credits and each 30-second loop about 1,200, so the
ambience is best made with the API, which costs far less per second. Prices are as published by ElevenLabs at the
time of writing; check the app if they've changed.

**Licensing:** the free plan allows non-commercial use only and requires attribution to
elevenlabs.io. The game credits ElevenLabs on its How to Play page, and the README and
`assets/sounds/CREDITS.md` do too.

## Style

From [lore.md](lore.md): melancholy folk-horror with warmth; grounded, earthy, slightly
muffled sounds, as if heard by torchlight underground.

- **No bells or chimes anywhere, except `bell`.** The abbey's bells fell silent, and that
  silence is canon until the lamplighter rings the great bell. That one toll is the only
  bell in the game.
- **No music or melody** in ambience, and **no intelligible words** in any sound.
- The player is never gendered, so player vocal sounds (grunts, breaths) should be
  gender-neutral.

Every prompt below already ends with the right exclusions, so paste it as is.

## Movement

| File | Duration | Notes | Prompt |
| --- | --- | --- | --- |
| `step` | 0.5 s | 3 takes | A single soft footstep of a leather boot on dusty stone, close and dry. No echo, no music. |
| `splash` | 0.5 s | 2 takes | One footstep sloshing through ankle-deep water on a stone floor, short and wet. No music. |

## Combat

| File | Duration | Notes | Prompt |
| --- | --- | --- | --- |
| `swing` | 0.5 s | 2 takes | A quick whoosh of a short sword swung through the air, close, with no impact. No music. |
| `wall_crack` | 0.5 s | 2 takes | A heavy blow against an old stone wall that holds: one dull crack of stone and a dry sift of falling grit. No voice, no music. |
| `wall_break` | 1.5 s |  | A section of old crypt wall giving way: a deep crack, blocks tumbling and a long slide of rubble, then dust and small stones settling. No voice, no music. |
| `hit` | 0.5 s | 3 takes | A blunt, meaty blade strike landing on a creature: a short thud with a slight crunch. No voice, no music. |
| `crit` | 1 s |  | A heavy, sharp blade strike with a hard metallic ring on impact, punchy and satisfying. No voice, no music. |
| `hurt` | 1 s | 2 takes | A short pained grunt from an adventurer taking a blow, breathy and gender-neutral. No words, no music. |
| `alert` | 0.5 s |  | A short, tense stinger as a creature notices you: a low plucked string with a quick rising scrape. No bells, no melody. |
| `death_rat` | 1 s |  | A rat's sharp dying squeak followed by a brief scrabble of tiny claws on stone. No music. |
| `death_slime` | 1 s |  | A slime creature collapsing: a thick, gloopy squelch ending in a wet bubbling splat. No music. |
| `death_goblin` | 1 s |  | A small goblin's guttural dying croak, raspy and inhuman, ending in a thud. No words, no music. |
| `death_skeleton` | 1.5 s |  | A skeleton collapsing: dry bones clattering and rattling into a heap on a stone floor. No music. |
| `death_gloamwing` | 1 s |  | A large cave bat's thin, piercing dying shriek and a last leathery flutter of wings, then a soft thump on dirt. No music. |
| `death_cragback` | 1.5 s |  | A heavy armored cave creature collapsing: a deep stony crunch and grinding plates, then a slow scrape of claws settling on rock. No voice, no music. |
| `death_slagspitter` | 1.5 s |  | A squat, heat-cracked rock creature dying in a cave: a wet, hissing gurgle like water on hot iron, a dull crack of cooling stone, then a slow ticking as it settles. No voice, no music. |
| `death_hollow_mother` | 2 s |  | A huge swollen insect-like cave crawler dying: a long, wet, rattling wheeze, a soft bursting squelch, and many tiny skittering legs going still on rock. No voice, no words, no music. |
| `deflect` | 0.5 s | 2 takes | A blade glancing off a hard stony shell: a dull, gritty clack with a short scrape and no ring. No voice, no music. |
| `death_warden` | 2.5 s |  | A huge robed figure collapsing in a stone crypt: a long, hollow, rattling exhale, then heavy cloth, old bones and iron crumpling onto flagstones, and a deep settling silence. Dark and weighty. No words, no bells, no music. |
| `warden_chain` | 1.5 s |  | A heavy rusted iron chain being whirled overhead in a stone crypt: a rising whoosh with loose links rattling and grinding, ending in a sharp metallic snap as it is cast out. No ringing, no bells, no voice, no music. |
| `warden_cleave` | 1 s |  | A huge figure heaving a heavy rusted iron chain back and sweeping it low and wide through the air in a stone crypt: a short grinding rattle of links drawn back, then one deep, heavy whoosh. No impact, no ringing, no bells, no voice, no music. |
| `ember_flare` | 1 s |  | A sudden hiss and low whump as hot embers flare up out of a crack in dark rock, a short spit of sparks fading into a soft crackle. No voice, no music. |
| `slag_lob` | 1 s |  | A thick glob of molten rock being coughed up and hurled in a high arc in a dark cave: a wet gurgling hawk, a hot hiss, and a rising whistle of something burning through the air. No voice, no music. |
| `slag_impact` | 1 s |  | A lump of molten slag splashing down on cold stone: a heavy wet splat with a sharp hiss and spit of sparks, then crackling as it cools. No voice, no music. |
| `egg_break` | 0.5 s |  | A leathery egg-sac split open by a blow: a short, wet, tearing pop with a little slop of fluid. No voice, no music. |
| `sac_hatch` | 1 s |  | Many tiny creatures bursting out of a leathery egg-sac at once: a wet tearing split, then a flurry of high, thin chittering and skittering. No words, no music. |
| `flare` | 1 s |  | A lantern raised and flared up in a stone crypt: a sudden bright whoosh of flame bursting outward with a sharp crackling hiss, then a quick fading shimmer. No bells, no chimes, no voice, no music. |
| `death_eel` | 1 s |  | A large eel dying in shallow cave water: a thrashing slap and splash, a wet rasping gurgle, then water lapping still. No voice, no music. |
| `eel_charge` | 1 s |  | Electricity building under dark water in a stone cave: a low, rising electrical hum with a crackle of tiny sparks and a faint bubbling, growing tense. No voice, no ringing, no bells, no music. |
| `eel_shock` | 1 s |  | A sudden violent electric discharge through water in a cave: one sharp, loud crackling zap with a hissing, spluttering splash, then silence. No voice, no ringing, no bells, no music. |
| `player_death` | 3 s |  | A somber, low descending drone with a faint last exhaled breath, fading into silence. Dark and final. No bells, no melody, no words. |

## Items and progress

| File | Duration | Notes | Prompt |
| --- | --- | --- | --- |
| `coin` | 0.5 s | 2 takes | A few old coins clinking together as they are scooped into a leather purse. No music. |
| `potion_pickup` | 0.5 s |  | A small glass vial clinking softly against another as it's tucked into a pouch. No music. |
| `clapper` | 1 s |  | A heavy iron object lifted from a stone floor with effort: a dull, low scrape and clank, no resonance. No ringing, no bells, no chimes, no music. |
| `curio` | 0.5 s |  | A small trinket of bone and old iron lifted off a stone floor and dropped into a pouch: a soft dry rattle and a tiny muffled clink. No ringing, no bells, no chimes, no music. |
| `drink` | 1.5 s |  | Pulling the cork from a small glass bottle, one quick gulp, then a soft relieved exhale. Gender-neutral, no words, no music. |
| `brazier_light` | 1.5 s |  | A cold iron brazier catching light: a quick scrape of flint, then a soft rising whoosh as oiled coals take flame and settle into a low steady crackle. No voice, no bells, no music. |
| `chest_open` | 1.5 s |  | An old iron-bound wooden chest opened in a stone crypt: a latch snapping free, a short creak of rusted hinges and the lid thudding back, with a faint spill of coin. No voice, no music. |
| `restless_rise` | 1.5 s |  | A long-dead man in a linen shroud heaving himself upright from a stone floor: a dry creak of old joints, cloth dragging over grit, and one slow, hollow outward breath. No words, no growl, no music. |
| `laid_to_rest` | 2 s |  | A linen-wrapped body settling onto a stone slab at last: a soft rustle of cloth, a long breath let go, and a single candle catching with a tiny flutter. Peaceful and quiet. No words, no bells, no music. |
| `level_up` | 1.5 s |  | A warm, rising shimmer like a lantern flame flaring brighter, uplifting and soft. No bells, no chimes, no melody. |

## Travel

| File | Duration | Notes | Prompt |
| --- | --- | --- | --- |
| `door_open` | 1 s |  | A heavy old oak door with iron bands pushed open in a stone crypt: a short, dry groan of rusted hinges and a soft scrape of wood over flagstones. No knock, no slam, no voice, no music. |
| `door_close` | 0.5 s |  | A heavy old oak door swung shut in a stone crypt: a brief hinge creak, then one dull, solid wooden thud as it settles into its frame. No echoing slam, no latch ring, no voice, no music. |
| `stairs` | 1.5 s |  | Several footsteps hurrying down worn stone stairs into a deeper, colder, echoing space. No music. |
| `rope` | 1.5 s |  | Climbing a hemp rope hand over hand: creaking fibers, effortful gender-neutral breaths, a final scrape onto stone. No words, no music. |
| `well_drain` | 2 s |  | A brimming old stone well suddenly thrown empty: a deep gurgling heave, a burst of water, heavy drops slapping down on grass and stone, then the rest rushing away down a long echoing shaft. No voice, no music. |

## Interface

| File | Duration | Notes | Prompt |
| --- | --- | --- | --- |
| `ui_move` | 0.5 s |  | A tiny, soft wooden click, like a bead sliding on an abacus. No music. |
| `ui_confirm` | 0.5 s |  | A soft, warm wooden knock with a faint papery rustle, like gently closing a leather-bound book. No music. |
| `ui_back` | 0.5 s |  | A soft, muted wooden tap, lower and duller than a confirming click. No music. |
| `talk` | 0.5 s |  | A short rustle of parchment, like a page being turned in a quiet room. No voice, no music. |
| `purchase` | 1 s |  | Coins counted onto a wooden shop counter, then a small cloth sack set down with a soft clunk. No music. |
| `denied` | 0.5 s |  | A short, low wooden thud, like a palm pressed flat on a counter in refusal. No music. |

## Story

| File | Duration | Notes | Prompt |
| --- | --- | --- | --- |
| `bell` | 6 s |  | One single toll of a huge, very old bronze abbey bell, heard from just below the tower: a deep, slightly dull strike that swells and hangs in the cold evening air, then fades slowly with a long, warm hum. One strike only, no melody, no voices, no music. |
A sound with no files yet plays a stand-in from `Sfx::stand_in` in `src/sounds.rs`
(currently `death_skeleton` for `death_warden`, `coin` for `clapper`, `swing` for
`warden_chain`, `warden_cleave`, `brazier_light` and `ember_flare`, `level_up` for `flare`, `denied` for `door_open` and `door_close`, `hit` for `wall_crack`,
`death_cragback` for `wall_break`, `coin` for `curio`, `door_open` for `chest_open`, `death_skeleton` for `restless_rise`, and `level_up` for `laid_to_rest`); remove the stand-in once the real files are in.
`warden_chain`, `warden_cleave` and `slag_lob`, `level_up` for `flare`, `denied` for `door_open` and `door_close`, `hit` for `wall_crack`,
`death_cragback` for `wall_break`, `coin` for `curio`, `door_open` for `chest_open`, `death_cragback` for `death_slagspitter`, `splash` for `slag_impact` and `well_drain`, and `death_slime` for `death_hollow_mother`, `egg_break` and `sac_hatch`); remove the stand-in once the real files are in.

The game trims trailing silence, so short sounds like `ui_move` can be generated at
0.5 seconds and still play as a quick click.

## Ambience (Loop on, download as MP3)

Each kind of place has its own **bed**, which plays throughout it and crossfades to the
next on the way up or down. A place whose bed has no file yet plays the nearest one that
does (`Ambience::stand_in` in `src/sounds.rs`): the Undercroft and Ossuary fall back to
`ambience_crypt`, the Drowned Caves and Black Hollows to `ambience_caverns`.

| File | Duration | Prompt |
| --- | --- | --- |
| `ambience_town` | 30 s | Evening in a small, fading village in a forest clearing: gentle wind in the trees, crickets, an occasional distant owl, the faint crackle of a lantern, and, barely audible beneath it all, a low steady hum. Calm and slightly melancholy. No music, no voices, no bells. |
| `ambience_undercroft` | 30 s | The broad cellars beneath an old ruined abbey: dry, still air in wide pillared sandstone halls with a soft, roomy hollowness, a faint breath of wind sighing down a stair far above, the occasional creak of old timber and a light patter of falling grit. Quiet and almost calm, with a faint unease beneath. No music, no voices, no bells. |
| `ambience_crypt` | 30 s | Inside an ancient stone crypt: still, cold air, slow water drips echoing in the distance, faint settling of dust and stone, and a very low underground drone. Eerie, sparse and quiet. No music, no voices, no bells. |
| `ambience_ossuary` | 30 s | Deep in a cramped ossuary of heaped bones and narrow stone passages: close, dead, dry air with no water at all, the occasional soft clatter of a bone settling on a pile, a dry rattle somewhere down a passage, faint trickling grit, and a low, heavy drone beneath it all. Claustrophobic and full of dread. No music, no voices, no bells. |
| `ambience_caverns` | 30 s | Deep inside a vast natural cave: hollow wind moaning through tunnels, water drips with long echoes, distant shifting rock, and the occasional faint skitter. Dark, deep and lonely. No music, no voices, no bells. |
| `ambience_drowned` | 30 s | Caves half flooded with still, black, cold water: slow heavy lapping against rock, deep hollow plunks of drops falling into water with long echoes, the occasional gurgle of water draining somewhere unseen, and cold damp air. Dark, cold and lonely. No music, no voices, no bells. |
| `ambience_hollows` | 30 s | A vast, open underground darkness of red-black rock: a very deep, slow rumble far below, low dry wind moving across a huge empty space, and the faint, sparse crackle and tick of embers drifting up out of cracks in the stone floor. Immense and ominous. No music, no voices, no bells. |

**Layers** play on top of the bed, louder the closer the lamplighter is to what makes them
and muffled when it is out of sight. They are silent until generated.

| File | Duration | Prompt |
| --- | --- | --- |
| `ambience_water` | 20 s | Close by, shallow water lying in a stone chamber: gentle lapping, a soft trickle and the occasional drip into a still pool. Quiet and intimate, with little echo. No music, no voices, no bells. |
| `ambience_candles` | 20 s | A few candles burning in a small, still stone shrine: the soft flutter and breathing of small flames and an occasional tiny sputter of wax. Very quiet and close. No music, no voices, no bells, no chimes. |
| `ambience_warden_hall` | 30 s | A wide, pillared stone hall where something huge waits in the dark: a low, oppressive drone, the slow creak and occasional faint clink of a heavy iron chain hanging still, a dull rattle of old iron keys, and cold air moving between the pillars. Tense and foreboding. No music, no voices, no ringing, no bells. |

The low hum in `ambience_town` is the humming well that Pell mentions (see lore.md's
Phenomena section). Keep it subtle. Occasional sounds like the owl will repeat every loop,
so if one stands out too much, regenerate or pick a quieter variation. `ambience_water`
plays near the town pond, the crypts' flooded rooms and the cave pools, and quietly all
through the Drowned Caves; `ambience_candles` near shrine candles; `ambience_warden_hall`
in and around the Warden's hall until the Warden is laid to rest.
