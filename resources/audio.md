# Audio prompt sheet

Prompts for generating every sound in the game with an AI audio tool (for example
ElevenLabs Sound Effects or Stable Audio). The game loads sounds from `assets/sounds/`
by the file names below; any that are missing are silent. The catalog lives in
`src/sounds.rs`, and a test checks that every sound there has an entry here.

## File requirements

- **Format:** Ogg Vorbis (`.ogg`, preferred) or uncompressed WAV (`.wav`). MP3 and Opus
  aren't supported, so convert them (see below).
- **Sample rate:** 44.1 kHz. The engine resamples anything else crudely.
- **Channels:** mono for effects, stereo for ambience. Surround files are rejected.
- **Effects** must start instantly: trim any leading silence. Normalize peaks to about
  -1 dBFS; the game sets the relative mix itself.
- **Ambience** loops must be seamless (no click or gap at the loop point), 45 to 60 seconds
  long, and noticeably quieter and calmer than the effects.
- **Takes:** for sounds marked "takes", save two or three variations as `name_1.ogg`,
  `name_2.ogg`, and so on. The game picks one at random each time so repeats don't sound
  mechanical. A single `name.ogg` also works.

Converting with ffmpeg (effects, then ambience):

```
ffmpeg -i in.mp3 -af silenceremove=start_periods=1:start_threshold=-50dB -ar 44100 -ac 1 -c:a libvorbis -q:a 5 step_1.ogg
ffmpeg -i in.mp3 -ar 44100 -ac 2 -c:a libvorbis -q:a 5 ambience_crypt.ogg
```

After adding files, use **Esc → Developer → Reload sounds** to hear them without
restarting. Record every file in `assets/sounds/CREDITS.md`.

## Style

From [lore.md](lore.md): melancholy folk-horror with warmth; grounded, earthy, slightly
muffled sounds, as if heard by torchlight underground.

- **No bells or chimes anywhere.** The abbey's bells fell silent, and that silence is canon.
- **No music or melody** in ambience, and **no intelligible words** in any sound.
- The player is never gendered, so player vocal sounds (grunts, breaths) should be
  gender-neutral.

Every prompt below already ends with the right exclusions. Paste it as is, then add the
tool's own duration setting.

## Movement

| File | Length | Notes | Prompt |
| --- | --- | --- | --- |
| `step` | 0.2-0.4 s | 3 takes | A single soft footstep of a leather boot on dusty stone, close and dry. No echo, no music. |
| `splash` | 0.3-0.5 s | 2 takes | One footstep sloshing through ankle-deep water on a stone floor, short and wet. No music. |

## Combat

| File | Length | Notes | Prompt |
| --- | --- | --- | --- |
| `swing` | 0.2-0.4 s | 2 takes | A quick whoosh of a short sword swung through the air, close, with no impact. No music. |
| `hit` | 0.2-0.4 s | 3 takes | A blunt, meaty blade strike landing on a creature: a short thud with a slight crunch. No voice, no music. |
| `crit` | 0.4-0.7 s |  | A heavy, sharp blade strike with a hard metallic ring on impact, punchy and satisfying. No voice, no music. |
| `hurt` | 0.3-0.6 s | 2 takes | A short pained grunt from an adventurer taking a blow, breathy and gender-neutral. No words, no music. |
| `alert` | 0.3-0.6 s |  | A short, tense stinger as a creature notices you: a low plucked string with a quick rising scrape. No bells, no melody. |
| `death_rat` | 0.4-0.8 s |  | A rat's sharp dying squeak followed by a brief scrabble of tiny claws on stone. No music. |
| `death_slime` | 0.5-1.0 s |  | A slime creature collapsing: a thick, gloopy squelch ending in a wet bubbling splat. No music. |
| `death_goblin` | 0.5-1.0 s |  | A small goblin's guttural dying croak, raspy and inhuman, ending in a thud. No words, no music. |
| `death_skeleton` | 0.6-1.2 s |  | A skeleton collapsing: dry bones clattering and rattling into a heap on a stone floor. No music. |
| `player_death` | 2-3 s |  | A somber, low descending drone with a faint last exhaled breath, fading into silence. Dark and final. No bells, no melody, no words. |

## Items and progress

| File | Length | Notes | Prompt |
| --- | --- | --- | --- |
| `coin` | 0.3-0.6 s | 2 takes | A few old coins clinking together as they are scooped into a leather purse. No music. |
| `potion_pickup` | 0.3-0.5 s |  | A small glass vial clinking softly against another as it's tucked into a pouch. No music. |
| `drink` | 0.8-1.2 s |  | Pulling the cork from a small glass bottle, one quick gulp, then a soft relieved exhale. Gender-neutral, no words, no music. |
| `level_up` | 0.8-1.5 s |  | A warm, rising shimmer like a lantern flame flaring brighter, uplifting and soft. No bells, no chimes, no melody. |

## Travel

| File | Length | Notes | Prompt |
| --- | --- | --- | --- |
| `stairs` | 1.0-1.5 s |  | Several footsteps hurrying down worn stone stairs into a deeper, colder, echoing space. No music. |
| `rope` | 1.0-1.5 s |  | Climbing a hemp rope hand over hand: creaking fibers, effortful gender-neutral breaths, a final scrape onto stone. No words, no music. |

## Interface

| File | Length | Notes | Prompt |
| --- | --- | --- | --- |
| `ui_move` | 0.05-0.1 s |  | A tiny, soft wooden click, like a bead sliding on an abacus. No music. |
| `ui_confirm` | 0.1-0.3 s |  | A soft, warm wooden knock with a faint papery rustle, like gently closing a leather-bound book. No music. |
| `ui_back` | 0.1-0.2 s |  | A soft, muted wooden tap, lower and duller than a confirming click. No music. |
| `talk` | 0.3-0.6 s |  | A short rustle of parchment, like a page being turned in a quiet room. No voice, no music. |
| `purchase` | 0.6-1.0 s |  | Coins counted onto a wooden shop counter, then a small cloth sack set down with a soft clunk. No music. |
| `denied` | 0.2-0.4 s |  | A short, low wooden thud, like a palm pressed flat on a counter in refusal. No music. |

## Ambience (stereo, seamless loops)

| File | Length | Prompt |
| --- | --- | --- |
| `ambience_town` | 45-60 s | Evening in a small, fading village in a forest clearing: gentle wind in the trees, crickets, an occasional distant owl, the faint crackle of a lantern, and, barely audible beneath it all, a low steady hum. Calm and slightly melancholy. Seamless loop. No music, no voices, no bells. |
| `ambience_crypt` | 45-60 s | Inside an ancient stone crypt: still, cold air, slow water drips echoing in the distance, faint settling of dust and stone, and a very low underground drone. Eerie, sparse and quiet. Seamless loop. No music, no voices, no bells. |
| `ambience_caverns` | 45-60 s | Deep inside a vast natural cave: hollow wind moaning through tunnels, water drips with long echoes, distant shifting rock, and the occasional faint skitter. Dark, deep and lonely. Seamless loop. No music, no voices, no bells. |

The low hum in `ambience_town` is the humming well that Pell mentions (see lore.md's
Phenomena section). Keep it subtle.
