//! Game state and the real-time simulation.
//!
//! Movement is grid-based but not turn-based: every actor has a cooldown that
//! ticks down in real time, and acts (moves or attacks) whenever it reaches zero.

use crate::bounty::{self, Bounty, Stage, Task};
use crate::checkpoint;
use crate::class::{self, Class};
use crate::conductor::{Mood, Tension};
use crate::content::duties;
use crate::content::props::Decor;
use crate::content::quest::QUEST;
use crate::content::shapes::Shape;
use crate::curio::{self, CurioId, Whereabouts};
use crate::deeds::{Fact, Gesture, Hearsay, Return, Tally};
use crate::fov;
use crate::gamepad::{self, Button};
use crate::lore;
use crate::map::{self, DIRS8, Map, Tile};
use crate::night::{Night, shape_fits};
use crate::notebook::{self, Event, Feat, Hint};
use crate::oil::{self, Effect, Might, OilId};
use crate::profile::{self, RunRecord};
use crate::records::{self, Records, Unlocked};
use crate::restore::{self, Fund, Restoration};
use crate::rng::Rng;
use crate::sounds::{Ambience, Sfx};
use crate::start::{self, Start};
use crate::tileset as ts;
use crate::townsfolk::{self, Choice, Goto, Milestone, Passerby, Progress, Slot, Townsperson};
use crate::vow::{self, Vow};
use macroquad::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, VecDeque};

pub use crate::content::monsters::{Bit, ChainSpec, FOV_RADIUS, Kind, Topple};
use crate::content::monsters::{HatchSpec, LaySpec, LobSpec, ShockSpec, Spray};
/// Sight radius in town, which is lit by lanterns and windows.
const TOWN_LIGHT: i32 = 18;
pub const TEXT_LIFE: f32 = 0.9;
/// How fast floating words climb, in tiles a second.
const TEXT_RISE: f32 = 0.8;
/// How long a word keeps its line to itself, and how close (in tiles) another
/// has to be born to count as crowding it.
const TEXT_LANE_HOLD: f32 = 0.6;
const TEXT_LANE_REACH: f32 = 0.9;
/// Lines of floating words that can stack at one spot.
pub const TEXT_LANES: u8 = 4;
const MAX_MESSAGES: usize = 6;
const WATER_SLOWDOWN: f32 = 1.8;
/// Each level costs this much XP times the current level.
const XP_PER_LEVEL: i32 = 16;
/// Sparks in the ring that bursts from the player on a level-up.
const LEVEL_UP_SPARKS: usize = 16;
/// Sparks that leap from a brazier as it catches.
const BRAZIER_SPARKS: usize = 14;
/// Townsfolk hold still while the player is within this many tiles.
const TALK_RANGE: i32 = 4;
/// Tiles away at which a nearby ambience layer (water, candles) fades to nothing.
/// A foe on the hunt this near (in king's moves) is a fight, seen or not.
const THREAT_REACH: i32 = 5;
const AMBIENT_REACH: i32 = 6;
/// How far Pell's sheep stray from the middle of their pasture.
const PASTURE: i32 = 3;
/// How near a villager calls out to the lamplighter about their last trip, in tiles.
const CALL_RANGE: i32 = 4;
/// How long a villager's words hang over them, and the least time between two calls.
pub const SPEECH_SECS: f32 = 5.0;
const CALL_GAP: f32 = 7.0;
/// Calls in one visit; anyone else keeps theirs for a conversation.
const MAX_CALLS: u32 = 3;
/// Seconds a gesture takes.
pub const GESTURE_SECS: f32 = 0.7;

/// Seconds a passer-by waits before passing remark again.
const REMARK_GAP: f32 = 4.0;
/// Seconds the level-up halo and HUD glow last.
pub const LEVEL_UP_GLOW: f32 = 1.4;
/// After being knocked back, a monster loses this long before it can act.
const KNOCKBACK_STAGGER: f32 = 0.25;
/// How fast a knocked-back actor slides to its new tile, in tiles per second.
/// A berserk caster brings the hall down in this many falls at least, one for every pillar left if that is more.
const RAGE_FALLS: usize = 3;
/// Pillars on its head that count as beating it that way: one more than it pulls down unbaited.
const BAITED_PILLARS: i32 = 2;
/// How long each fall is marked before it lands, and what it does to whoever is under it (a share of a normal blow).
pub const RAGE_WARNING: f32 = 0.7;
const RAGE_DAMAGE: (i32, i32) = (3, 2);
const KNOCKBACK_SPEED: f32 = 14.0;
/// Knocked into a wall, or into another monster, a monster loses this much longer
/// than the shove alone would cost it.
const SLAM_STAGGER: f32 = 0.4;
/// Knocked into a wall, a monster also takes this much damage, whatever its hide.
const SLAM_DAMAGE: i32 = 2;
/// Seconds a monster knocked into water is slowed, on top of the wading itself.
const WATER_SLOW_TIME: f32 = 2.0;
/// Sparks for each tile of a storm oil's bolt, and in the ring of a grave oil's burst.
const BOLT_SPARKS: f32 = 9.0;
const GRAVE_SPARKS: usize = 24;
/// The lamp flare: seconds before it can be raised again, how long it staggers
/// everything it drives back, the beat it costs the lamplighter, and how long its
/// burst of light shows.
pub const FLARE_COOLDOWN: f32 = 14.0;
const FLARE_STAGGER: f32 = 0.9;
const FLARE_RECOVERY: f32 = 0.3;
pub const FLARE_GLOW: f32 = 0.45;
/// The beat it costs to throw a chest open.
const CHEST_TIME: f32 = 0.35;
/// What a chest holds, by weight: gold, a curio or a lamp oil.
const CHEST_FINDS: [(Find, i32); 3] = [(Find::Gold, 45), (Find::Curio, 30), (Find::Oil, 25)];
/// Gold in a chest: a base between these, and so much more for each level down.
const CHEST_GOLD: (i32, i32) = (15, 30);
const CHEST_GOLD_PER_DEPTH: i32 = 8;
/// How long the simulation freezes as a blow lands, so it has weight: on a hit, a crit and a kill.
const HITSTOP_HIT: f32 = 0.05;
const HITSTOP_CRIT: f32 = 0.09;
const HITSTOP_KILL: f32 = 0.12;
/// A struck figure shows pure white for this long, then red for `FLASH_RED`.
pub const FLASH_WHITE: f32 = 0.03;
pub const FLASH_RED: f32 = 0.15;
/// How far (in tiles, a sixteenth each pixel) an attacker darts toward its target
/// and the target is driven back from it.
pub const LUNGE: f32 = 3.0 / 16.0;
const RECOIL: f32 = 2.0 / 16.0;
/// On the lamplighter's death the world runs at `DEATH_SLOWMO_SCALE` speed for
/// `DEATH_SLOWMO` seconds, then the lamp gutters out over `DEATH_GUTTER` seconds
/// before the death card comes up (fading in over `DEATH_CARD_FADE`).
pub const DEATH_SLOWMO: f32 = 0.5;
const DEATH_SLOWMO_SCALE: f32 = 0.3;
pub const DEATH_GUTTER: f32 = 1.1;
const DEATH_CARD_FADE: f32 = 0.5;
/// Remains kept per level; the oldest give way.
const REMAINS_MAX: usize = 160;
/// Seconds it takes to drink a potion, during which the player can do nothing
/// else. The potion heals as the last of it goes down.
pub const DRINK_TIME: f32 = 1.0;
/// Seconds after a potion goes down before the next can be drunk: potions reset a fight, they don't stream.
pub const QUEASY_TIME: f32 = 8.0;
/// Most health one potion restores. Its 40% is the whole of a small pool early on, but a flat cap keeps potions from
/// scaling with the player's level: deep down they patch a wound, they don't undo a fight.
pub const POTION_HEAL_CAP: i32 = 32;
/// Extra recovery after a monster's blow whiffs: the opening a dodge earns.
const WHIFF_RECOVERY: f32 = 0.4;
/// The first blow into an opening (a monster whose swing found no one) does this many times its damage.
const PUNISH: i32 = 2;
/// One in this many of a level's monsters spawn within `GUARD_RANGE` steps of the stairs down.
const GUARD_SHARE: i32 = 4;
const GUARD_RANGE: i32 = 8;
/// Chance a monster placed in a creature's haunt is of that kind, when it can
/// be met at this depth; otherwise it is picked as anywhere else, so it may be
/// that kind anyway.
const HAUNT_PULL: f32 = 0.5;
/// Most roaming monsters a level is laid out with, however deep (closets, lakes and the deep creatures come on top).
const MONSTER_CAP: i32 = 32;

/// How many monsters roam a level at `depth`: two more a level (a third as many again), up to `MONSTER_CAP`.
fn roaming_monsters(depth: i32) -> i32 {
    ((4 + depth * 2) * 4 / 3).min(MONSTER_CAP)
}

/// A closet's pack holds at most this many monsters plus its depth, however big the closet is.
const CLOSET_PACK_BASE: i32 = 2;
/// A walled-up closet's pack springs once the lamplighter is this few steps from the
/// floor in front of its wall: passing by, not only walking up to it.
const AMBUSH_REACH: i32 = 2;
/// From this many steps off, with the wall in view, the pack can be heard at it and
/// dust sifts down: the warning a careful player gets.
const AMBUSH_TELL: i32 = 8;
/// Seconds between one stir behind the wall and the next.
const AMBUSH_STIR: f32 = 1.6;
/// Once the wall is down, seconds before the pack moves (least, and how much more at
/// most, so that they don't move as one): time to see what's coming.
const AMBUSH_START: (f32, f32) = (0.25, 0.35);
/// How many times a closet's usual gold a walled-up one holds: springing it should pay.
const AMBUSH_HOARD: i32 = 2;
/// Chance a closet's pack has dressed it as their haunt.
const CLOSET_DRESSED: f32 = 0.75;
/// Share of potion spawns kept, on the floor and in monster drops (the shop is unaffected).
const POTION_RATE: f32 = 0.35;
/// Chance a slain monster drops a potion, before `POTION_RATE`.
const POTION_DROP: f32 = 0.12;
/// A slain monster drops gold on a roll from `POTION_DROP` up to this.
const GOLD_DROP: f32 = 0.5;
/// Seconds anyone spends heaving a shut door open before they can move on.
/// Seconds the lamplighter kneels to light a brazier. A blow breaks it.
pub const KNEEL_TIME: f32 = 1.0;
/// Share of full health that lighting a level's last brazier restores.
const BRAZIER_HEAL: (i32, i32) = (1, 5);
/// Damage a skeleton takes on top of any blow while it stands in brazier light.
const BRAZIER_BONUS: i32 = 1;
/// What an ember crack flaring under someone does, plus one more for every two
/// depths below the Black Hollows' first.
const EMBER_DAMAGE: i32 = 6;
/// An ember crack's flare is heard within this many tiles.
const EMBER_HEARD: i32 = 7;
pub const DOOR_TIME: f32 = 0.45;
/// Seconds after a patroller opens a door until it pulls it shut behind it.
const DOOR_CLOSE_DELAY: f32 = 2.4;
/// Share of the monsters that roam (those not keeping watch at the stair) who
/// walk a patrol round rather than wandering: about one monster in five overall.
const PATROL_SHARE: f32 = 0.25;
/// Chance that a crypt level with a shrine holds a torn page in one of them.
const PAGE_CHANCE: f32 = 0.7;
/// Patrollers stroll: their steps take this much longer than a chase's.
const PATROL_PACE: f32 = 1.5;
/// Seconds a patroller stands at each stop on its round.
const PATROL_PAUSE: (f32, f32) = (1.0, 3.0);
/// Extra seconds a patroller spends hunting after finding a door left open, on
/// top of its own trail memory (`Stats::memory`) before an alert monster gives up the trail.
const DOOR_SUSPICION: f32 = 8.0;
/// Healing potions the lamplighter can carry at once. Read through `Game::potion_cap`, so a boon or
/// curio can raise it later.
pub const POTION_CAP: i32 = 5;
/// Mixed with the depth to seed a daily descent's levels.
const LEVEL_SEED: u64 = 0x9E37_79B9_7F4A_7C15;
/// What is left in a quiet room lies within this many steps of its farthest corner from the ladder.
const QUIET_DEEP: i32 = 4;
/// Share of monster closets that hold a curio among their gold, and of cracked-wall
/// caches that hold one instead of gold alone.
const CLOSET_CURIO: f32 = 0.25;
/// The first foe stands within this many steps of where its theme asks.
const FIRST_FOE_SLACK: i32 = 3;
/// A theme's purse lies within this many tiles (each way) of the arrival point.
const PURSE_REACH: i32 = 5;
const CACHE_CURIO: f32 = 0.4;
/// With the Warden's keys, how long a closet pack that sees the lamplighter takes
/// to stir.
const KEYS_WAKE: f32 = 3.0;
/// With Clover's collar, how many tiles nearer than usual monsters notice you.
const COLLAR_SHRINK: i32 = 2;
/// With the headsman's whetstone, what blows given, and blows taken, are multiplied by.
const WHETSTONE_GIVEN: (i32, i32) = (3, 2);
const WHETSTONE_TAKEN: (i32, i32) = (5, 4);
/// With grave-tallow, health back for each kill, and the share of a potion's healing kept.
const TALLOW_KILL_HEAL: i32 = 3;
const TALLOW_POTION: (i32, i32) = (1, 2);
/// With the cracked lens, the share of the flare's usual wait, and how much longer
/// than usual monsters keep the trail.
const LENS_FLARE: f32 = 0.5;
const LENS_TRAIL: f32 = 2.0;
/// With the rat-bone charm, how near the lamplighter a rat comes before it backs off.
const CHARM_RANGE: i32 = 5;
/// With Wick-ash, hit points the lamp flare restores for each foe it drives back.
const ASH_HEAL: i32 = 2;
/// How the lamplighter comes up out of the old well, in seconds from arriving. The first time it is full:
/// it heaves until `WELL_BURST`, when the water is thrown out and falls. Every time after begins at `WELL_CLIMB`.
pub const WELL_BURST: f32 = 0.8;
pub const WELL_CLIMB: f32 = 1.0;
/// Out of the shaft, and over the rim onto the grass.
pub const WELL_RIM: f32 = 1.45;
pub const WELL_OUT: f32 = 1.75;
/// The last of the splashed water has soaked away.
pub const WELL_DRY: f32 = 3.5;

/// What the well-bucket leaves of a potion's healing, as a fraction.
const BUCKET_HEAL: (i32, i32) = (3, 4);

/// The boss's fall, in seconds from the killing blow: it reels until
/// `FALL_TOPPLE`, topples until it hits the floor at `FALL_DROP` (when the
/// clapper falls from its robes), and is gone at `FALL_END`.
pub const FALL_TOPPLE: f32 = 0.7;
pub const FALL_DROP: f32 = 1.4;
pub const FALL_END: f32 = 3.2;
/// Motes of dust thrown up where the Warden hits the floor.
const FALL_DUST: usize = 20;
/// Sparks in the ring that bursts from the player on taking up the relic.
const RELIC_SPARKS: usize = 24;

/// Screen pixels per tile at the default zoom; sign layout is designed for that view.
const VIEW_TPX: f32 = ts::TILE * ts::DEFAULT_ZOOM;
/// Level-sign font sizes and line heights, in tiles (shared with the renderer).
/// At the default zoom the fonts are 30px and 18px, so the five-line town sign
/// fits in the three tiles of dark below the town.
pub const SIGN_TITLE: f32 = 30.0 / VIEW_TPX;
pub const SIGN_BODY: f32 = 18.0 / VIEW_TPX;
pub const SIGN_TITLE_LINE: f32 = 1.3;
pub const SIGN_BODY_LINE: f32 = 1.4;
/// Rough glyph advance as a fraction of font size, for sizing the sign's box.
const GLYPH_W: f32 = 0.55;

/// A rectangle given in screen pixels of the 1280x800 window at default zoom,
/// converted to tiles relative to the player (who sits at the screen centre).
const fn view_rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x: (x - 640.0) / VIEW_TPX, y: (y - 400.0) / VIEW_TPX, w: w / VIEW_TPX, h: h / VIEW_TPX }
}

/// The opening screen, and the HUD panels within it that signs should avoid.
const SIGN_VIEW: Rect = view_rect(0.0, 0.0, 1280.0, 800.0);
/// Signs keep this far (in tiles) inside the screen edges, so no glyph is clipped.
const SIGN_MARGIN: f32 = 0.5;
const SIGN_SAFE: Rect = Rect::new(
    SIGN_VIEW.x + SIGN_MARGIN,
    SIGN_VIEW.y + SIGN_MARGIN,
    SIGN_VIEW.w - 2.0 * SIGN_MARGIN,
    SIGN_VIEW.h - 2.0 * SIGN_MARGIN,
);
#[rustfmt::skip]
const SIGN_KEEP_OUT: [Rect; 5] = [
    view_rect(0.0, 0.0, 356.0, 265.0),    // Stats panel, a floor's duty and curios, top left at the large interface size (taller while the clapper is carried).
    view_rect(1040.0, 0.0, 240.0, 168.0), // Minimap, top right.
    view_rect(0.0, 608.0, 448.0, 192.0),  // Message log, bottom left.
    view_rect(560.0, 676.0, 160.0, 92.0), // Action bar, bottom centre.
    view_rect(688.0, 768.0, 592.0, 32.0), // Controls hint, bottom right.
];

/// What a chest can hold.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Find {
    Gold,
    Curio,
    Oil,
}

/// What the lamp's oil has done to a monster (see `oil::Effect`): seconds left of each.
#[derive(Clone, Copy, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Oiled {
    pub burning: f32,
    /// Until the fire next hurts it.
    next_burn: f32,
    pub frozen: f32,
    pub marked: f32,
}

/// A caster with pillars, beaten down without them: it thrashes, and brings its hall down before it falls.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Rage {
    /// Falls still to come.
    pub falls: u8,
    /// Seconds until the next one lands.
    pub timer: f32,
    /// Where it lands: reddened until it does.
    pub marks: Vec<IVec2>,
}

#[derive(Serialize, Deserialize)]
pub struct Actor {
    pub kind: Kind,
    /// Logical tile position.
    pub pos: IVec2,
    /// Smoothed position used for rendering, in tile units.
    pub draw: Vec2,
    pub hp: i32,
    pub max_hp: i32,
    pub atk: (i32, i32),
    pub cooldown: f32,
    pub alive: bool,
    pub alert: bool,
    /// Lies in wait in a monster closet, not wandering, until roused.
    lurking: bool,
    /// Seconds a lurking monster has had the lamplighter in sight while still
    /// stirring (only with the Warden's keys, which slow the waking).
    #[serde(default)]
    rousing: f32,
    /// The monster closet it belongs to (an index into `Map::closets`), for the
    /// feat of clearing one unharmed.
    #[serde(default)]
    closet: Option<usize>,
    /// An eel that has not yet broken the surface: unseen and unattackable as it
    /// patrols its lake, until the player comes close.
    pub submerged: bool,
    /// Walks a round of the level's halls instead of wandering, opening doors
    /// and shutting them behind it, and grows wary at doors left open.
    pub patrol: bool,
    /// A patroller's way to the next stop on its round, next step first.
    route: Vec<IVec2>,
    /// Seconds since an alert monster last saw the player.
    lost: f32,
    /// Remaining time of the hit flash: white while above `FLASH_RED`, then red.
    pub flash: f32,
    /// Attack lunge offset, decays to zero.
    pub bump: Vec2,
    /// The direction of the last blow taken, scaled by how fresh it is: the
    /// figure is squashed along it, and relaxes back to zero.
    #[serde(skip)]
    pub squash: Vec2,
    pub flip: bool,
    /// Remaining wind-up of a telegraphed attack, aimed in `windup_dir`. The blow
    /// lands on that tile when it runs out, so stepping off it dodges.
    pub windup: f32,
    pub windup_dir: IVec2,
    /// Time left in which a hit knocks this monster back: the opening after
    /// its blow whiffs.
    pub(crate) exposed: f32,
    /// Seconds left of lying open under a fallen pillar: its mail turns nothing while it does (see `Topple`).
    #[serde(default)]
    pub reeling: f32,
    /// How many pillars have come down on it. What they did to it never heals.
    #[serde(default)]
    pub crushed: i32,
    /// Seconds it has fought with every pillar of its hall standing (see `Topple::patience`).
    #[serde(default)]
    pub patient: f32,
    /// Its last thrashing, while that lasts (see `Rage`).
    #[serde(default)]
    pub rage: Option<Rage>,
    /// The opening has already been punished (see `PUNISH`); reset once it closes.
    #[serde(skip)]
    punished: bool,
    /// Seconds left of being slowed by a shove into water: steps take as long as
    /// wading does, wherever they lead.
    #[serde(default)]
    pub slowed: f32,
    #[serde(default)]
    pub oiled: Oiled,
    /// Remaining wind-up of a cast chain, which lashes along `chain_path` when it
    /// runs out. Stepping off the path dodges it.
    pub chain: f32,
    pub chain_path: Vec<IVec2>,
    /// Seconds until the chain can be cast again.
    chain_ready: f32,
    /// Remaining wind-up of a cleave, which sweeps across `cleave_arc` when it
    /// runs out. Stepping out of the arc dodges it.
    pub cleave: f32,
    pub cleave_arc: Vec<IVec2>,
    /// Seconds until the next cleave.
    cleave_ready: f32,
    /// Remaining flight of a lobbed glob of slag, which lands on `lob_at` when it
    /// runs out. Stepping off the tiles it splashes dodges it.
    #[serde(default)]
    pub lob: f32,
    #[serde(default)]
    pub lob_at: IVec2,
    /// Seconds until the next lob.
    #[serde(default)]
    lob_ready: f32,
    /// Remaining time of laying a sac on `lay_at`.
    #[serde(default)]
    pub lay: f32,
    #[serde(default)]
    pub lay_at: IVec2,
    /// Seconds until the next sac.
    #[serde(default)]
    lay_ready: f32,
    /// Seconds until an egg-sac hatches.
    #[serde(default)]
    pub hatch: f32,
    /// Remaining charge of an eel's shock, which discharges through `shock_area`
    /// (every tile of water it reaches) when it runs out. Leaving the area dodges it.
    pub shock: f32,
    pub shock_area: Vec<IVec2>,
    /// Seconds until the next shock can be charged.
    shock_ready: f32,
    /// Speed of the current step in tiles per second, so `draw` glides at the
    /// same pace the step takes.
    step_speed: f32,
    /// Steps walked, counting part-way through the current one; picks the walk frame.
    pub stride: f32,
    /// Its place in one of the night's encounters, if it has one (see `packs.rs`).
    #[serde(default)]
    pub part: Option<Part>,
    /// Remaining time of a lookout's call for the rest of its pack.
    #[serde(default)]
    pub call: f32,
    /// Seconds until a creature that can't be put down gets up again; while it lies there it is no one's foe.
    #[serde(default)]
    pub down: f32,
    /// Seconds it will go on standing in its own niche, to be laid to rest (see `duty.rs`).
    #[serde(default)]
    pub settled: f32,
}

impl Actor {
    pub(crate) fn new(kind: Kind, pos: IVec2, depth: i32) -> Self {
        let s = kind.stats();
        // Creatures that spawn at random toughen for every level below where they first turn up.
        let bonus = s.native_depth().map_or(0, |first| (depth - first).max(0));
        let hp = s.hp + bonus * s.growth.hp;
        let abonus = bonus * s.growth.atk_thirds / 3;
        Self {
            kind,
            pos,
            draw: pos.as_vec2(),
            hp,
            max_hp: hp,
            atk: (s.atk.0 + abonus, s.atk.1 + abonus),
            // Monsters get a grace period on spawn; the player can act at once.
            cooldown: if kind == Kind::Player { 0.0 } else { 0.5 },
            alive: true,
            alert: false,
            lurking: false,
            rousing: 0.0,
            closet: None,
            submerged: s.traits.swims.is_some(),
            patrol: false,
            route: Vec::new(),
            lost: 0.0,
            flash: 0.0,
            bump: Vec2::ZERO,
            squash: Vec2::ZERO,
            flip: false,
            windup: 0.0,
            windup_dir: IVec2::ZERO,
            exposed: 0.0,
            reeling: 0.0,
            crushed: 0,
            patient: 0.0,
            rage: None,
            punished: false,
            slowed: 0.0,
            oiled: Oiled::default(),
            chain: 0.0,
            chain_path: Vec::new(),
            chain_ready: s.traits.chain.map_or(0.0, |c| c.first),
            cleave: 0.0,
            cleave_arc: Vec::new(),
            cleave_ready: s.traits.cleave.map_or(0.0, |c| c.first),
            lob: 0.0,
            lob_at: IVec2::ZERO,
            lob_ready: s.traits.lob.map_or(0.0, |c| c.first),
            lay: 0.0,
            lay_at: IVec2::ZERO,
            lay_ready: s.traits.lay.map_or(0.0, |c| c.first),
            hatch: s.traits.hatch.map_or(0.0, |c| c.after),
            shock: 0.0,
            shock_area: Vec::new(),
            shock_ready: s.traits.shock.map_or(0.0, |c| c.first),
            step_speed: 1.0 / s.move_delay,
            stride: 0.0,
            part: None,
            call: 0.0,
            down: 0.0,
            settled: 0.0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum ItemKind {
    Potion,
    Gold(i32),
    /// The Warden's key, the duty of one floor (see `duty.rs`).
    Key,
    /// What the quest's boss drops, carried home (see `content::quest::Relic`).
    Relic,
    Curio(CurioId),
    /// A flask of lamp oil. Stepping on it pours it into the lamp, and the oil it replaces is left there.
    Oil(OilId),
    /// A torn page of the wardens' records, lying in a shrine. Which page it is
    /// is settled on picking it up (see `Records::next_page`).
    Page,
}

#[derive(Serialize, Deserialize)]
pub struct Item {
    pub kind: ItemKind,
    pub pos: IVec2,
}

/// The Warden's last moments, played out where it fell (drawn by `render.rs`).
#[derive(Serialize, Deserialize)]
pub struct Fall {
    pub kind: Kind,
    pub pos: IVec2,
    pub draw: Vec2,
    pub flip: bool,
    /// Seconds since the killing blow.
    pub age: f32,
    /// Whether the relic and the gold have fallen from its robes yet.
    dropped: bool,
}

/// Words held across the screen for a story moment, with an optional sprite above them.
pub struct Banner {
    /// A title line followed by smaller lines.
    pub lines: &'static [&'static str],
    pub icon: Option<usize>,
    /// Value of `Game::time` when it went up.
    pub at: f32,
}

/// A line of words held near the top of the screen: a first-time hint, or a feat just earned.
pub struct Toast {
    /// A small line above the words, as on a feat.
    pub title: Option<&'static str>,
    pub text: String,
    /// Value of `Game::time` when it went up.
    pub at: f32,
}

/// World-space positions below are in tile units.
pub struct FloatText {
    pub pos: Vec2,
    pub text: String,
    pub color: Color,
    pub age: f32,
    /// Which line it floats on: words born together at one spot stack upward a
    /// line each (the renderer knows how tall a line is) instead of overprinting.
    pub lane: u8,
}

pub struct Particle {
    pub pos: Vec2,
    pub vel: Vec2,
    pub color: Color,
    pub life: f32,
    /// What `life` started as.
    pub span: f32,
    pub bit: Bit,
    /// Across, in sheet pixels.
    pub size: f32,
    /// How fast it sheds speed, per second.
    pub drag: f32,
}

impl Particle {
    fn dot(pos: Vec2, vel: Vec2, color: Color, life: f32) -> Self {
        Self { pos, vel, color, life, span: life, bit: Bit::Dot, size: 1.0, drag: 5.0 }
    }
}

/// How long a slain creature lingers as a white flash after the blow.
pub const GHOST_LIFE: f32 = 0.14;

/// A creature that has just been killed, held in view a beat longer as a flash
/// of white, which fades over `GHOST_LIFE` (its clock starts when the hitstop ends).
pub struct Ghost {
    pub kind: Kind,
    pub draw: Vec2,
    pub flip: bool,
    pub life: f32,
}

/// Where something died, left on the floor for good (as long as the level is kept).
#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Remains {
    pub kind: Kind,
    pub pos: IVec2,
}

/// Counts a glide from `before` to `after`, on the way to `pos`, into `stride`
/// in steps: a diagonal step is as long as a straight one. Arriving rounds it
/// off, so every step starts on a whole number.
fn walk(stride: &mut f32, before: Vec2, after: Vec2, pos: IVec2) {
    let moved = (after - before).length();
    let left = pos.as_vec2() - before;
    if moved > 0.0 && moved <= 1.5 {
        let diagonal = left.x.abs() > 1e-4 && left.y.abs() > 1e-4;
        *stride += moved / if diagonal { std::f32::consts::SQRT_2 } else { 1.0 };
    }
    if after == pos.as_vec2() {
        *stride = stride.round();
    }
}

/// Which of its two walk frames a figure shows: mid-step it strides on one leg,
/// the next step on the other, and at rest or between steps it stands.
pub fn stride_frame(stride: f32, draw: Vec2, pos: IVec2) -> Option<usize> {
    let mid = (0.2..0.8).contains(&stride.fract());
    (draw != pos.as_vec2() && mid).then_some(stride as usize % 2)
}

/// A resident of Hollowmere, walking about the town.
#[derive(Serialize, Deserialize)]
pub struct Npc {
    /// Index into `townsfolk::ALL`.
    pub who: usize,
    pub pos: IVec2,
    pub draw: Vec2,
    pub flip: bool,
    pub stride: f32,
    home: IVec2,
    timer: f32,
    /// What they are calling out, hanging over them for `SPEECH_SECS`.
    #[serde(skip)]
    pub speech: Option<Speech>,
}

/// A line a villager calls out as the lamplighter goes by, and the gesture with it.
pub struct Speech {
    pub text: String,
    pub gesture: Gesture,
    /// Seconds since it was said.
    pub age: f32,
}

impl Npc {
    pub fn person(&self) -> &'static Townsperson {
        &townsfolk::ALL[self.who]
    }
}

/// Someone (or some sheep) going about their business in town.
#[derive(Serialize, Deserialize)]
pub struct Walker {
    /// Index into `townsfolk::PASSERSBY`.
    pub what: usize,
    pub pos: IVec2,
    pub draw: Vec2,
    pub flip: bool,
    pub stride: f32,
    timer: f32,
    /// The errand being walked to.
    goal: IVec2,
    /// Steps in a row someone else was in the way.
    blocked: u8,
    /// Seconds until they'll pass remark again.
    hush: f32,
}

impl Walker {
    pub fn kind(&self) -> &'static Passerby {
        &townsfolk::PASSERSBY[self.what]
    }
}

/// The town as it was left while the player is up in the belfry.
#[derive(Serialize, Deserialize)]
struct GroundFloor {
    map: Map,
    npcs: Vec<Npc>,
    walkers: Vec<Walker>,
    sign: Sign,
    level_start: f32,
}

/// An open conversation (the UI lives in `talk.rs`).
pub struct Talk {
    /// Index into `townsfolk::ALL`.
    pub who: usize,
    pub topic: usize,
    /// Which alternative greeting was picked.
    pub greeting: usize,
    /// What they make of the lamplighter's last trip, said ahead of the greeting.
    pub news: Option<String>,
    /// `None` while showing the greeting, else the follow-up node.
    pub node: Option<usize>,
    pub shopping: bool,
    /// Giving to Hollowmere's restoration instead of talking.
    pub funding: bool,
    /// What they are saying about a restoration, in place of the topic.
    pub remark: Option<Restoration>,
    /// How many restorations are done, which decides whether they have anything to say.
    pub restored: usize,
    pub selected: usize,
    /// Outcome of the last purchase or gift: (message, succeeded).
    pub notice: Option<(String, bool)>,
    /// While Hask talks about his bounty, what he says in place of the topic's nodes.
    pub bounty: Option<bounty::Talk>,
}

impl Talk {
    pub fn person(&self) -> &'static Townsperson {
        &townsfolk::ALL[self.who]
    }

    pub fn text(&self, deepest: i32) -> String {
        if let Some(r) = self.remark {
            return townsfolk::fill(self.person().remarks[r as usize], deepest);
        }
        let topic = &self.person().topics[self.topic];
        if let Some(b) = &self.bounty {
            return b.text.clone();
        }
        let raw = match self.node {
            None => topic.greetings[self.greeting],
            Some(n) => topic.nodes[n].text,
        };
        let text = townsfolk::fill(raw, deepest);
        match &self.news {
            Some(news) if self.node.is_none() => format!("{news}\n{text}"),
            _ => text,
        }
    }

    /// The replies on offer. Whoever keeps the fund can always be given to, and once
    /// anything is restored everyone can be asked about it; both come just before the
    /// farewell.
    pub fn choices(&self) -> Vec<&'static Choice> {
        if let Some(b) = &self.bounty {
            return b.choices.iter().collect();
        }
        if self.remark.is_some() {
            let more = (self.restored > 1).then_some(&townsfolk::MORE_REMARKS);
            return more.into_iter().chain([&townsfolk::BYE]).collect();
        }
        let topic = &self.person().topics[self.topic];
        let mut choices: Vec<&'static Choice> = match self.node {
            None => topic.choices,
            Some(n) => topic.nodes[n].choices,
        }
        .iter()
        .collect();
        if self.node.is_some() {
            return choices;
        }
        let mut extra = Vec::new();
        if self.person().keeps_fund {
            extra.push(&townsfolk::FUND);
        }
        if self.restored > 0 {
            extra.push(&townsfolk::REMARK);
        }
        if extra.is_empty() {
            return choices;
        }
        // Slot them in before the farewell; where there isn't one, they come last, then a farewell.
        match choices.iter().rposition(|c| c.goto == Goto::End) {
            Some(at) => {
                choices.splice(at..at, extra);
            }
            None => {
                choices.extend(extra);
                choices.push(&townsfolk::BYE);
            }
        }
        choices
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ware {
    Potion,
    /// Index into `townsfolk::GEAR`.
    Gear(usize),
}

pub const WARES: [Ware; 11] = [
    Ware::Potion,
    Ware::Gear(0),
    Ware::Gear(1),
    Ware::Gear(2),
    Ware::Gear(3),
    Ware::Gear(4),
    Ware::Gear(5),
    Ware::Gear(6),
    Ware::Gear(7),
    Ware::Gear(8),
    Ware::Gear(9),
];

impl Ware {
    pub fn name(self) -> &'static str {
        match self {
            Ware::Potion => "Healing Potion",
            Ware::Gear(i) => townsfolk::GEAR[i].name,
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            Ware::Potion => "Restores 40% of your health, up to 32. [Q] to drink.",
            Ware::Gear(i) => townsfolk::GEAR[i].blurb,
        }
    }

    /// The price before any discount; `Game::price` is what the player pays.
    pub fn price(self) -> i32 {
        match self {
            Ware::Potion => townsfolk::POTION_PRICE,
            Ware::Gear(i) => townsfolk::GEAR[i].price,
        }
    }

    pub fn sprite(self) -> usize {
        match self {
            Ware::Potion => ts::POTION,
            Ware::Gear(i) if townsfolk::GEAR[i].slot == Slot::Weapon => ts::SWORD,
            Ware::Gear(_) => ts::ARMOR,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stock {
    Available,
    Owned,
    /// Needs the named lower tier first.
    Locked(&'static str),
    /// Not sold, by the lamplighter's vow.
    Foresworn,
    TooDear,
    /// Can't carry any more of it.
    Full,
}

/// Text painted into the darkness near the start of a level, anchored to the map.
#[derive(Serialize, Deserialize)]
pub struct Sign {
    /// Top-left tile and size of the block of void the text is centered in.
    pub min: IVec2,
    pub size: IVec2,
    /// A title line followed by smaller body lines.
    pub lines: Vec<String>,
}

impl Sign {
    /// Places the sign in the dark near `near`, where the player arrives.
    fn place(map: &Map, near: IVec2, lines: Vec<String>) -> Self {
        let full = Self::fit(map, near, lines.clone());
        if !full.covers_floor(map) {
            return full;
        }
        // Cramped start: fall back to just the title if that fits in the dark.
        let title = Self::fit(map, near, lines[..1].to_vec());
        if title.covers_floor(map) { full } else { title }
    }

    fn fit(map: &Map, near: IVec2, lines: Vec<String>) -> Self {
        let width = lines
            .iter()
            .enumerate()
            .map(|(i, l)| l.chars().count() as f32 * GLYPH_W * if i == 0 { SIGN_TITLE } else { SIGN_BODY })
            .fold(0.0, f32::max);
        let height = SIGN_TITLE * SIGN_TITLE_LINE + (lines.len() - 1) as f32 * SIGN_BODY * SIGN_BODY_LINE;
        // One tile of margin on every side.
        let size = ivec2(width.ceil() as i32 + 2, height.ceil() as i32 + 2);
        Self { min: map.find_void(near, size, SIGN_SAFE, &SIGN_KEEP_OUT), size, lines }
    }

    /// Whether any open ground lies under the text (margins excluded).
    fn covers_floor(&self, map: &Map) -> bool {
        (self.min.y + 1..self.min.y + self.size.y - 1)
            .any(|y| (self.min.x + 1..self.min.x + self.size.x - 1).any(|x| map.tile(ivec2(x, y)).walkable()))
    }
}

/// One frame of player intent, decoupled from the keyboard so the simulation
/// can be driven by tests.
#[derive(Clone, Copy, Default, Serialize, Deserialize)]
pub struct Input {
    pub dir: IVec2,
    pub quaff: bool,
    /// Raise the lamp flare (see `Game::flare`).
    pub flare: bool,
    pub descend: bool,
    pub restart: bool,
    /// Which carried curio (0 to 2) to leave behind for the one underfoot, with a full pouch.
    pub pick: Option<usize>,
}

impl Input {
    pub fn read() -> Self {
        let down = |keys: &[KeyCode]| keys.iter().any(|&k| is_key_down(k));
        let pressed = |keys: &[KeyCode]| keys.iter().any(|&k| is_key_pressed(k));
        let mut dir = IVec2::ZERO;
        if down(&[KeyCode::W, KeyCode::Up, KeyCode::Kp8, KeyCode::Kp7, KeyCode::Kp9]) {
            dir.y -= 1;
        }
        if down(&[KeyCode::S, KeyCode::Down, KeyCode::Kp2, KeyCode::Kp1, KeyCode::Kp3]) {
            dir.y += 1;
        }
        if down(&[KeyCode::A, KeyCode::Left, KeyCode::Kp4, KeyCode::Kp7, KeyCode::Kp1]) {
            dir.x -= 1;
        }
        if down(&[KeyCode::D, KeyCode::Right, KeyCode::Kp6, KeyCode::Kp9, KeyCode::Kp3]) {
            dir.x += 1;
        }
        if dir == IVec2::ZERO {
            dir = gamepad::dir();
        }
        Self {
            dir,
            quaff: pressed(&[KeyCode::Q]) || gamepad::pressed(Button::Quaff),
            flare: pressed(&[KeyCode::F]) || gamepad::pressed(Button::Flare),
            descend: pressed(&[KeyCode::Space, KeyCode::Enter, KeyCode::E]) || gamepad::pressed(Button::Confirm),
            restart: pressed(&[KeyCode::R]) || gamepad::pressed(Button::Confirm),
            pick: [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3].into_iter().position(is_key_pressed),
        }
    }
}

/// A dungeon level the player has left, kept as it was for their return.
#[derive(Serialize, Deserialize)]
struct Level {
    map: Map,
    /// Its monsters (never the player).
    monsters: Vec<Actor>,
    items: Vec<Item>,
    #[serde(default)]
    remains: Vec<Remains>,
}

/// The lamplighter coming up out of the old well, for the renderer.
#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Surfacing {
    /// Seconds in; see `WELL_BURST` and those after it.
    pub age: f32,
    /// The well was full: this is the climb that drains it.
    pub drains: bool,
}

/// What a save leaves out, being over in a moment, but the simulation goes by. With it a run goes on from a save exactly
/// as it would have (see `serve`). A new `serde(skip)` field that changes how a run plays belongs here too.
#[derive(Serialize, Deserialize)]
pub struct Moment {
    hitstop: f32,
    flow: Vec<i32>,
    flow_origin: IVec2,
    last_stir: f32,
    kneeling: Option<(IVec2, f32)>,
    hold_after_talk: bool,
    offer: Option<CurioId>,
    call_gap: f32,
    surfacing: Option<Surfacing>,
    /// `Actor::punished`, for each of the actors.
    punished: Vec<bool>,
}

/// Where the player comes out on entering a level.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Arrival {
    /// At the ladder up, having come down the stairs (or at the town's own start).
    Ladder,
    /// At the stairs down, having climbed the ladder from the level below.
    StairsDown,
    /// At the rope, having come from town (or, in town, where the rope comes up).
    Rope,
}

#[derive(Serialize, Deserialize)]
pub struct Message {
    pub text: String,
    #[serde(with = "crate::save::color")]
    pub color: Color,
    pub age: f32,
}

/// Everything about a run that a save keeps. Fields marked `skip` are fleeting
/// (effects, sounds, an open conversation) and start empty when a run is loaded.
#[derive(Serialize, Deserialize)]
pub struct Game {
    rng: Rng,
    pub map: Map,
    pub depth: i32,
    /// Index 0 is always the player.
    pub actors: Vec<Actor>,
    pub items: Vec<Item>,
    #[serde(skip)]
    pub texts: Vec<FloatText>,
    #[serde(skip)]
    pub particles: Vec<Particle>,
    #[serde(skip)]
    pub ghosts: Vec<Ghost>,
    /// Where things died on this level, drawn as marks on the floor.
    #[serde(default)]
    pub remains: Vec<Remains>,
    /// Seconds left of the freeze a blow lands with: nothing moves while it runs.
    #[serde(skip)]
    pub hitstop: f32,
    /// Whether blows freeze the simulation and the lamplighter's death plays in slow
    /// motion. Off until the main loop turns it on, as the Screen shake option
    /// allows, so headless play (tests, the balance bot) runs without the pauses.
    #[serde(skip)]
    pub hit_feel: bool,
    /// Seconds since the lamplighter died.
    #[serde(skip)]
    pub death_age: f32,
    /// Drives the look of particles, apart from `rng` so that sparks and
    /// gore never change what the run rolls.
    #[serde(skip, default = "fx_rng")]
    fx: Rng,
    pub messages: Vec<Message>,
    /// Distance-to-player field that monsters descend to chase the player.
    #[serde(skip)]
    pub(crate) flow: Vec<i32>,
    #[serde(skip, default = "no_flow")]
    flow_origin: IVec2,
    /// When the packs behind false walls were last given a chance to stir.
    #[serde(skip)]
    last_stir: f32,
    pub level: i32,
    pub xp: i32,
    pub gold: i32,
    pub potions: i32,
    /// Seconds left of drinking a potion; the player is helpless until it runs out.
    pub drinking: f32,
    /// Seconds a drunk potion still sits heavy: no second one goes down until it passes.
    #[serde(default)]
    pub queasy: f32,
    /// Kneeling to light the brazier at `.0`, or to pray over whoever stands in the niche there, with seconds left. A blow breaks it.
    #[serde(skip)]
    kneeling: Option<(IVec2, f32)>,
    /// Seconds until the lamp flare can be raised again.
    #[serde(default)]
    pub flare_ready: f32,
    /// The oil in the lamp, which changes what the flare does (see `oil.rs`).
    #[serde(default)]
    pub oil: Option<OilId>,
    /// Seconds left of the flare's burst of light, for the renderer.
    #[serde(skip)]
    pub flare_glow: f32,
    pub kills: i32,
    pub dead: bool,
    pub time: f32,
    pub shake: f32,
    pub camera: Vec2,
    pub sign: Sign,
    /// Value of `time` when the current level began.
    pub level_start: f32,
    /// Townsfolk; empty below ground.
    pub npcs: Vec<Npc>,
    /// Passers-by and sheep wandering the town; empty below ground.
    pub walkers: Vec<Walker>,
    /// While the player is up in the belfry, the town below.
    ground_floor: Option<GroundFloor>,
    /// Drives the townsfolk's wandering, apart from `rng` so that town life
    /// doesn't change how the dungeon generates.
    folk_rng: Rng,
    #[serde(skip)]
    pub talk: Option<Talk>,
    /// Sounds requested this frame, with a gain (0 to 1). The game never plays
    /// audio itself; the main loop drains this into the audio player.
    #[serde(skip)]
    pub sounds: Vec<(Sfx, f32)>,
    /// Ignore movement until the keys are released after a conversation, so
    /// a held direction doesn't immediately re-open it.
    #[serde(skip)]
    hold_after_talk: bool,
    /// Footfalls keep time with the walk rather than with tiles, so diagonal
    /// steps (which take sqrt(2) as long) sound as brisk as straight ones. While
    /// walking, `stride` holds the footfall sound and the time between footfalls,
    /// and `footfall` counts down to the next one.
    #[serde(skip)]
    stride: Option<(Sfx, f32)>,
    #[serde(skip)]
    footfall: f32,
    /// Key of the class being played (see `class::ALL`).
    class: String,
    /// Equipped gear tiers (0 = starting kit).
    pub weapon: u8,
    pub armor: u8,
    pub deepest: i32,
    /// Floors left by the stair down with their duty undone. Each puts one more of the dead beside the Warden.
    #[serde(default)]
    pub left_undone: Vec<i32>,
    /// Where the bell's clapper is on its way home.
    #[serde(default)]
    pub clapper: Clapper,
    /// The stair under the well is still flooded: the bell has not rung in any run of this profile. Endless depths
    /// open with it. Off unless the main loop says otherwise (`set_bell`), so staged and measured runs dig on.
    #[serde(default)]
    pub flooded: bool,
    /// The bell has rung on this profile before, so later duties join the draw (see `Duty::drawn`).
    #[serde(default)]
    pub veteran: bool,
    /// Duties done since the last visit to town, not yet noticed there.
    #[serde(default)]
    pub news: Vec<String>,
    pub town_visits: u32,
    /// Curios carried, at most `curio::MAX_CARRIED` (see `curio.rs`).
    #[serde(default)]
    pub curios: Vec<CurioId>,
    /// Every curio found or laid out on a level so far this run, so that none
    /// turns up twice.
    #[serde(default)]
    curios_found: Vec<CurioId>,
    /// Curios that have come into view this run, for the trinkets page.
    #[serde(default)]
    curios_seen: Vec<CurioId>,
    /// Curios put down on purpose: stepping on one offers it rather than taking it.
    #[serde(default)]
    curios_laid: Vec<CurioId>,
    /// Curios lying in town, which is built afresh on each visit.
    #[serde(default)]
    town_curios: Vec<Item>,
    /// Depths where Pell's lucky fleece has already spared the lamplighter.
    #[serde(default)]
    pub fleece_spent: Vec<i32>,
    /// A curio underfoot that wasn't simply picked up: it is cursed, was put down on
    /// purpose, or the pouch is full. With room, `Input::descend` takes it; with none,
    /// `Input::pick` leaves one of the carried curios behind for it.
    #[serde(skip)]
    pub offer: Option<CurioId>,
    /// Captain Hask's bounty, if he has one for the lamplighter.
    #[serde(default)]
    pub bounty: Option<Bounty>,
    /// What Hollowmere knows of the lamplighter's trips, and has left to say of them.
    #[serde(default)]
    pub hearsay: Hearsay,
    /// Seconds until a villager may call out again.
    #[serde(skip)]
    call_gap: f32,
    /// Potions drunk this run, for the feat of going deep dry.
    #[serde(default)]
    pub potions_drunk: u32,
    /// Times the player has been struck this run.
    #[serde(default)]
    pub hits_taken: u32,
    /// For each monster closet whose pack has been roused (keyed by depth * 1000
    /// plus its index), `hits_taken` as the fight began.
    #[serde(default)]
    closet_fights: BTreeMap<i32, u32>,
    /// Story events reached: laying the Warden to rest, taking up the clapper it
    /// drops, then ringing the great bell with it.
    pub milestones: Vec<Milestone>,
    /// Value of `time` when the bell was rung, for the ending card.
    pub bell_rung_at: Option<f32>,
    /// Value of `time` at the last level-up, for the halo and HUD glow.
    pub level_up_at: Option<f32>,
    /// A rope has been climbed this run, which drained the old well and opened it as the way back down.
    #[serde(default)]
    pub well_drained: bool,
    /// Coming up out of the well, until the last of its water has soaked away.
    #[serde(skip)]
    pub surfacing: Option<Surfacing>,
    /// The Warden falling, from the killing blow until it is gone.
    pub fall: Option<Fall>,
    /// The last story banner put up.
    #[serde(skip)]
    pub banner: Option<Banner>,
    /// The last hint or feat put up.
    #[serde(skip)]
    pub toast: Option<Toast>,
    /// Hints and feats this run has come to; the main loop drains these into the notebook.
    #[serde(skip)]
    pub events: Vec<Event>,
    /// The town is regenerated from this seed on every visit so it stays the same.
    town_seed: u64,
    /// Dungeon levels visited this run, by depth, as they were left. Each is
    /// generated once and kept, so returning finds it as it was.
    levels: BTreeMap<i32, Level>,
    /// Set on arriving somewhere new (another level, the belfry): a good moment to
    /// save. The main loop clears it.
    #[serde(skip)]
    pub checkpoint: bool,
    /// What Hollowmere has been given across all runs. It belongs to the profile,
    /// not the run: the main loop hands it in (`set_fund`), and writes it back
    /// whenever `fund_changed` is set.
    #[serde(skip)]
    pub fund: Fund,
    #[serde(skip)]
    pub fund_changed: bool,
    /// Edric's records, kept across runs in a file of their own: the main loop loads
    /// them into each new `Game` and writes them out when they change.
    #[serde(skip)]
    pub records: Records,
    /// The vows sworn for this run (see `vow.rs`).
    #[serde(default)]
    pub vows: Vec<Vow>,
    /// The day of the daily descent this run is, as days since 1970-01-01. Its levels are
    /// laid out from the day's seed alone, so everyone playing that day gets the same dungeon.
    #[serde(default)]
    pub daily: Option<u32>,
    /// What last dealt the player a blow, for the history if it proves the last.
    #[serde(default)]
    pub slain_by: Option<Kind>,
    /// The last thing to hurt the player was an ember crack, not a creature.
    #[serde(default)]
    pub scorched: bool,
    /// Key of where the run began (see `start::ALL`).
    #[serde(default = "start::default_id")]
    pub start: String,
    /// Where the run's encounters come from (see `night.rs`).
    #[serde(default)]
    pub night: Night,
    /// A shape for every floor it suits, for looking at one (`--shape`).
    #[serde(skip)]
    pub shape: Option<Shape>,
}

/// How a new run differs from the default: where it begins, the daily descent and the vows sworn.
#[derive(Clone, Default)]
pub struct Setup {
    /// A daily descent always begins at the first start.
    pub start: &'static Start,
    pub daily: Option<u32>,
    pub vows: Vec<Vow>,
}

fn fx_rng() -> Rng {
    Rng::new(0xFEE1)
}

/// `Game::flow_origin` before any flow field has been worked out.
fn no_flow() -> IVec2 {
    ivec2(-1, -1)
}

impl Game {
    /// What `save::to_json` leaves out of this run.
    pub fn moment(&self) -> Moment {
        Moment {
            hitstop: self.hitstop,
            flow: self.flow.clone(),
            flow_origin: self.flow_origin,
            last_stir: self.last_stir,
            kneeling: self.kneeling,
            hold_after_talk: self.hold_after_talk,
            offer: self.offer,
            call_gap: self.call_gap,
            surfacing: self.surfacing,
            punished: self.actors.iter().map(|a| a.punished).collect(),
        }
    }

    /// Puts back what `moment` kept, on the run it was kept with.
    pub fn resume(&mut self, m: Moment) {
        self.hitstop = m.hitstop;
        self.flow = m.flow;
        self.flow_origin = m.flow_origin;
        self.last_stir = m.last_stir;
        self.kneeling = m.kneeling;
        self.hold_after_talk = m.hold_after_talk;
        self.offer = m.offer;
        self.call_gap = m.call_gap;
        self.surfacing = m.surfacing;
        for (a, punished) in self.actors.iter_mut().zip(m.punished) {
            a.punished = punished;
        }
    }

    pub fn new(seed: u64) -> Self {
        Self::with_class(seed, class::DEFAULT)
    }

    /// A new run, as `class` with its starting template.
    pub fn with_class(seed: u64, class: &Class) -> Self {
        let mut rng = Rng::new(seed);
        let town_seed = rng.next_u64();
        let map = map::generate(0, &mut Rng::new(town_seed));
        let mut player = Actor::new(Kind::Player, map.start, 1);
        player.hp = class.start.hp;
        player.max_hp = class.start.hp;
        player.atk = class.start.atk;
        let camera = map.start.as_vec2();
        let sign = Sign::place(&map, map.start, lore::level_sign(0));
        let mut game = Self {
            rng,
            map,
            depth: 0,
            actors: vec![player],
            items: Vec::new(),
            texts: Vec::new(),
            particles: Vec::new(),
            ghosts: Vec::new(),
            remains: Vec::new(),
            hitstop: 0.0,
            hit_feel: false,
            death_age: 0.0,
            fx: fx_rng(),
            messages: Vec::new(),
            flow: Vec::new(),
            flow_origin: no_flow(),
            last_stir: 0.0,
            level: 1,
            xp: 0,
            gold: class.start.gold,
            potions: class.start.potions,
            drinking: 0.0,
            queasy: 0.0,
            kneeling: None,
            flare_ready: 0.0,
            oil: None,
            flare_glow: 0.0,
            kills: 0,
            dead: false,
            time: 0.0,
            shake: 0.0,
            camera,
            sign,
            level_start: 0.0,
            npcs: Vec::new(),
            walkers: Vec::new(),
            ground_floor: None,
            folk_rng: Rng::new(town_seed ^ 0xF01C),
            talk: None,
            sounds: Vec::new(),
            hold_after_talk: false,
            stride: None,
            footfall: 0.0,
            class: class.id.to_string(),
            weapon: class.start.weapon,
            armor: class.start.armor,
            deepest: 0,
            town_visits: 0,
            well_drained: false,
            surfacing: None,
            curios: Vec::new(),
            curios_found: Vec::new(),
            curios_seen: Vec::new(),
            curios_laid: Vec::new(),
            town_curios: Vec::new(),
            fleece_spent: Vec::new(),
            offer: None,
            bounty: None,
            hearsay: Hearsay::default(),
            call_gap: 0.0,
            potions_drunk: 0,
            hits_taken: 0,
            closet_fights: BTreeMap::new(),
            milestones: Vec::new(),
            bell_rung_at: None,
            level_up_at: None,
            fall: None,
            banner: None,
            toast: None,
            events: Vec::new(),
            town_seed,
            levels: BTreeMap::new(),
            left_undone: Vec::new(),
            clapper: Clapper::Elsewhere,
            flooded: false,
            veteran: false,
            news: Vec::new(),
            checkpoint: false,
            fund: Fund::default(),
            fund_changed: false,
            records: Records::default(),
            vows: Vec::new(),
            daily: None,
            slain_by: None,
            scorched: false,
            start: start::default_id(),
            night: Night::Dealt,
            shape: None,
        };
        game.enter_level(0, Arrival::Ladder);
        game.log("Welcome to Hollowmere. The abbey stair to the north leads down.", GOLD);
        game
    }

    /// One line on how a fight stands, for `--play` traces: health, potions, then every living creature
    /// within eight tiles as `name(dx,dy) hp`, with `w` for a wind-up, `c` a chain, `h` a cleave and `x` an opening
    /// (seconds left).
    pub fn status(&self) -> String {
        let me = &self.actors[0];
        let mut near: Vec<&Actor> =
            self.actors[1..].iter().filter(|a| a.alive && (a.pos - me.pos).abs().max_element() <= 8).collect();
        near.sort_by_key(|a| (a.pos - me.pos).abs().max_element());
        let foes: Vec<String> = near
            .iter()
            .map(|a| {
                let d = a.pos - me.pos;
                let mut s = format!(
                    "{}({},{}) {}hp",
                    a.kind.named().trim_start_matches("a ").trim_start_matches("the "),
                    d.x,
                    d.y,
                    a.hp
                );
                if a.windup > 0.0 {
                    s += &format!(" w{:.2}", a.windup);
                }
                if a.chain > 0.0 {
                    s += &format!(" c{:.2}", a.chain);
                }
                if a.cleave > 0.0 {
                    s += &format!(" h{:.2}", a.cleave);
                }
                if a.exposed > 0.0 {
                    s += &format!(" x{:.1}", a.exposed);
                }
                s
            })
            .collect();
        format!(
            "{}hp/{} pot {} lvl {} | {}",
            me.hp.max(0),
            me.max_hp,
            self.potions,
            self.level,
            if foes.is_empty() { "-".to_string() } else { foes.join("  ") }
        )
    }

    pub fn player(&self) -> &Actor {
        &self.actors[0]
    }

    /// Whether a loaded run is whole: the player first among the actors, standing on
    /// the map, and every map's layers the right size. A save that isn't is refused.
    pub fn is_consistent(&self) -> bool {
        let whole = |m: &Map| {
            let n = (m.w.max(0) * m.h.max(0)) as usize;
            n > 0 && [m.tiles.len(), m.variant.len(), m.explored.len(), m.visible.len(), m.decor.len()] == [n; 5]
        };
        let player = self.actors.first().is_some_and(|p| p.kind == Kind::Player);
        player
            && self.actors[1..].iter().all(|a| a.kind != Kind::Player)
            && whole(&self.map)
            && self.map.in_bounds(self.player().pos)
            && self.levels.values().all(|l| whole(&l.map))
            && self.ground_floor.as_ref().is_none_or(|b| whole(&b.map))
    }

    pub fn xp_next(&self) -> i32 {
        self.level * XP_PER_LEVEL
    }

    /// How strongly the last level-up still shows, from 1 as it happens down to 0.
    pub fn level_up_glow(&self) -> f32 {
        self.level_up_at.map_or(0.0, |at| (1.0 - (self.time - at) / LEVEL_UP_GLOW).clamp(0.0, 1.0))
    }

    pub fn update(&mut self, dt: f32, input: &Input) {
        // A blow just landed: hold everything on that frame a moment.
        if self.hitstop > 0.0 {
            self.hitstop = (self.hitstop - dt).max(0.0);
            return;
        }
        self.time += dt;
        if self.dead {
            self.death_age += dt;
        }
        if self.dead && input.restart {
            self.restart();
        }
        if !self.dead {
            self.update_player(dt, input);
            self.refresh_view();
            self.update_ambushes();
            self.look_for_niche();
            self.update_oiled(dt);
            self.update_monsters(dt);
            self.update_duty(dt);
            self.update_haul(dt);
            self.update_embers(dt);
            self.update_doors(dt);
            self.update_npcs(dt);
            self.update_walkers(dt);
            if self.in_belfry() {
                // Town life goes on below, in view from up here.
                self.with_town_below(|g| {
                    g.update_npcs(dt);
                    g.update_walkers(dt);
                    g.glide_folk(dt);
                });
            }
            self.actors.retain(|a| a.alive);
            self.check_bounty();
            self.update_fall(dt);
        }
        // The lamplighter's last moment plays out slowly.
        let slow = self.dead && self.hit_feel && self.death_age < DEATH_SLOWMO;
        self.update_effects(if slow { dt * DEATH_SLOWMO_SCALE } else { dt });
        self.update_surfacing(dt);
    }

    /// How far the lamp has guttered since the lamplighter died, from 0 (burning
    /// as ever) to 1 (out, and the world black).
    pub fn gutter(&self) -> f32 {
        if self.dead { ((self.death_age - DEATH_SLOWMO) / DEATH_GUTTER).clamp(0.0, 1.0) } else { 0.0 }
    }

    /// How solid the death card is: 0 until the lamp is out, then fading in to 1.
    pub fn death_card(&self) -> f32 {
        if self.dead { ((self.death_age - DEATH_SLOWMO - DEATH_GUTTER) / DEATH_CARD_FADE).clamp(0.0, 1.0) } else { 0.0 }
    }

    /// Holds the death scene at `age` seconds in, for screenshots.
    pub fn hold_dying(&mut self, age: f32) {
        self.death_age = age;
    }

    /// Starts a fresh run, seeded from this one, from the same start and under the same vows.
    pub fn restart(&mut self) {
        let start = start::by_id(&self.start).unwrap_or_default();
        let setup = Setup { start, daily: None, vows: self.vows.clone() };
        self.restart_with(self.class(), setup);
    }

    /// Starts a fresh run as `class`: seeded from this one, or from the day's seed for a
    /// daily descent, with the vows sworn.
    pub fn restart_with(&mut self, class: &Class, setup: Setup) {
        let seed = match setup.daily {
            Some(day) => profile::daily_seed(day),
            None => self.rng.next_u64(),
        };
        let fund = std::mem::take(&mut self.fund);
        let records = std::mem::take(&mut self.records);
        let (flooded, veteran) = (self.flooded, self.veteran);
        *self = Game::with_class(seed, class);
        self.records = records;
        // A daily descent is the same hole for everyone.
        self.flooded = flooded && setup.daily.is_none();
        self.veteran = veteran && setup.daily.is_none();
        // What Hollowmere has been given stays given, whatever the run.
        self.set_fund(fund);
        self.daily = setup.daily;
        if setup.start.ready && setup.daily.is_none() {
            self.start = setup.start.id.to_string();
        }
        for info in vow::ALL.iter().filter(|i| setup.vows.contains(&i.vow)) {
            self.vows.push(info.vow);
            self.log(info.oath, GOLD);
        }
    }

    /// Told by the main loop whether the bell has ever been rung on this profile.
    pub fn set_bell(&mut self, rung: bool) {
        self.flooded = !rung && self.daily.is_none() && !self.has(Milestone::BellRung);
        self.veteran = rung && self.daily.is_none();
    }

    /// Whether `vow` was sworn for this run.
    pub fn vowed(&self, vow: Vow) -> bool {
        self.vows.contains(&vow)
    }

    /// The run as the history records it, ended on `day` by death or by being given up.
    pub fn run_record(&self, day: u32) -> RunRecord {
        RunRecord {
            day,
            class: self.class.clone(),
            depth: self.depth,
            deepest: self.deepest,
            level: self.level,
            time: self.time,
            kills: self.kills,
            died: self.dead,
            killer: if self.scorched { Some("an ember crack".to_string()) } else { self.slain_by.map(Kind::named) },
            bell: self.has(Milestone::BellRung),
            daily: self.daily.is_some(),
            vows: self.vows.clone(),
            start: self.start.clone(),
        }
    }

    /// How the run ended, if it has: "Slain by a rat on depth 12".
    pub fn cause_of_death(&self) -> Option<String> {
        self.dead.then(|| self.run_record(0).cause())
    }

    /// The class being played.
    pub fn class(&self) -> &'static Class {
        class::by_id(&self.class).unwrap_or(class::DEFAULT)
    }

    // ---------------------------------------------------------------- levels

    /// Takes the stairs down, arriving at the next level's ladder up. From
    /// town, the abbey stair always leads to the first level.
    pub fn descend(&mut self) {
        let next = self.depth + 1;
        self.enter_level(next, Arrival::Ladder);
        self.sound(Sfx::Stairs);
        let theme = self.map.theme.name();
        self.log(format!("You descend to depth {next} - the {theme}."), GOLD);
    }

    /// Climbs down the old well, back to the deepest level reached, coming out
    /// by its rope.
    pub fn descend_well(&mut self) {
        let next = self.deepest.max(1);
        self.enter_level(next, Arrival::Rope);
        self.sound(Sfx::Rope);
        let theme = self.map.theme.name();
        self.log(format!("You climb down the old well to depth {next} - the {theme}."), GOLD);
    }

    /// Climbs the ladder to the level above, arriving at its stairs down (or,
    /// from the first level, at the foot of the abbey stair in town).
    pub fn ascend(&mut self) {
        let next = self.depth - 1;
        self.enter_level(next, Arrival::StairsDown);
        self.sound(Sfx::Stairs);
        if next == 0 {
            self.log("You climb the ladder back up to Hollowmere.", GOLD);
        } else {
            let theme = self.map.theme.name();
            self.log(format!("You climb the ladder up to depth {next} - the {theme}."), GOLD);
        }
    }

    /// Climbs the rope back to town, coming up through the old well. The first
    /// climb of a run drains it, and leaves it open as the way back down.
    pub fn climb_rope(&mut self) {
        let drains = !std::mem::replace(&mut self.well_drained, true);
        self.enter_level(0, Arrival::Rope);
        self.surfacing = Some(Surfacing { age: if drains { 0.0 } else { WELL_CLIMB }, drains });
        self.actors[0].draw = self.map.well.as_vec2();
        self.sound(Sfx::Rope);
        if drains {
            self.log("The rope climbs a drowned shaft, and the water goes out of it as you come.", SKYBLUE);
            self.log("You come up in Hollowmere's old well. Climb back down it to return below.", GOLD);
        } else {
            self.log("You climb the rope back up through the old well.", GOLD);
        }
    }

    /// Whether the lamplighter is still in the well, and can do nothing else.
    fn in_well(&self) -> bool {
        self.surfacing.is_some_and(|s| s.age < WELL_OUT)
    }

    /// Brings the lamplighter up the well and over its rim.
    fn update_surfacing(&mut self, dt: f32) {
        let Some(s) = &mut self.surfacing else { return };
        let before = s.age;
        s.age += dt;
        let Surfacing { age, drains } = *s;
        if drains && before < WELL_BURST && age >= WELL_BURST {
            self.sound(Sfx::WellDrain);
            self.shake = self.shake.max(0.25);
        }
        if age < WELL_OUT {
            let over = ((age - WELL_RIM) / (WELL_OUT - WELL_RIM)).max(0.0);
            let p = &mut self.actors[0];
            p.draw = self.map.well.as_vec2().lerp(p.pos.as_vec2(), over);
        } else if before < WELL_OUT {
            let p = &mut self.actors[0];
            p.draw = p.pos.as_vec2();
        }
        if age >= WELL_DRY || (!drains && age >= WELL_OUT) {
            self.surfacing = None;
        }
    }

    /// Fits a run saved before the ropes came up in the well to the town as it is now: the old well
    /// was a pool there. A run that has been below keeps its quick way back down.
    pub fn mend_well(&mut self) {
        let well = self.map.well;
        if self.depth != 0 || self.in_belfry() || matches!(self.map.tile(well), Tile::Well | Tile::WellFull) {
            return;
        }
        self.well_drained = self.deepest > 0;
        for d in [ivec2(1, 0), ivec2(0, 1), ivec2(1, 1)] {
            self.map.set(well + d, Tile::Grass);
        }
        self.map.set(well, if self.well_drained { Tile::Well } else { Tile::WellFull });
    }

    /// The background loops to play and how loud (0 to 1): the bed for this
    /// kind of place in full, plus a layer for each thing close by that makes
    /// its own sound.
    pub fn ambience(&self) -> Vec<(Ambience, f32)> {
        let def = self.map.theme.def();
        let hall = if self.boss_alive() { self.nearness(|p| self.map.in_hall(p)) } else { 0.0 };
        let mut layers = vec![(Ambience::Water, def.water_layer * self.nearness(|p| self.map.tile(p) == Tile::Water))];
        for (decor, hum) in Decor::humming() {
            layers.push((hum, self.nearness(|p| self.map.decor(p) == decor)));
        }
        layers.push((QUEST.boss.hall.ambience, hall));
        std::iter::once((def.ambience, 1.0)).chain(layers.into_iter().filter(|&(_, gain)| gain > 0.0)).collect()
    }

    /// What the soundtrack is told of the run (see `conductor.rs`).
    pub fn mood(&self) -> Mood {
        let me = &self.actors[0];
        let mut tension = Tension::Calm;
        for foe in self.actors[1..].iter().filter(|a| a.alive && !a.submerged && a.kind.stats().traits.hatch.is_none())
        {
            let steps = (foe.pos - me.pos).abs().max_element();
            let seen = self.map.is_visible(foe.pos);
            let hunting = foe.alert && (seen || steps <= THREAT_REACH);
            tension = tension.max(match hunting {
                true if foe.kind == QUEST.boss.monster => Tension::Boss,
                true => Tension::Fight,
                false if seen => Tension::Wary,
                false => Tension::Calm,
            });
        }
        Mood {
            score: self.map.theme.def().score,
            tension,
            hurt: self.depth > 0 && me.hp * 10 <= me.max_hp * 3,
            dead: self.dead,
            bell: self.has(townsfolk::Milestone::BellRung),
        }
    }

    /// How close the nearest spot matching `is` lies to the player: 1 underfoot,
    /// falling to 0 at `AMBIENT_REACH` tiles. A spot out of sight counts half,
    /// muffled by the rock between.
    fn nearness(&self, is: impl Fn(IVec2) -> bool) -> f32 {
        let me = self.actors[0].pos;
        let mut best = 0.0f32;
        for dy in -AMBIENT_REACH..=AMBIENT_REACH {
            for dx in -AMBIENT_REACH..=AMBIENT_REACH {
                let p = me + ivec2(dx, dy);
                if !self.map.in_bounds(p) || !is(p) {
                    continue;
                }
                let near = 1.0 - ivec2(dx, dy).as_vec2().length() / (AMBIENT_REACH + 1) as f32;
                best = best.max(if self.map.is_visible(p) { near } else { near / 2.0 });
            }
        }
        best
    }

    fn sound(&mut self, sfx: Sfx) {
        self.sounds.push((sfx, 1.0));
    }

    /// A sound from somewhere on the map: heard only if that spot is in view,
    /// and quieter with distance.
    fn sound_at(&mut self, sfx: Sfx, at: IVec2) {
        if self.map.is_visible(at) {
            let dist = (at - self.actors[0].pos).as_vec2().length();
            let gain = (1.0 - 0.6 * dist / self.light_radius() as f32).clamp(0.3, 1.0);
            self.sounds.push((sfx, gain));
        }
    }

    fn enter_level(&mut self, depth: i32, arrival: Arrival) {
        let below = self.depth;
        // A Warden still falling drops the clapper at once, so it stays with the level.
        if self.fall.is_some() {
            self.drop_from_robes();
        }
        self.fall = None;
        if below == 0 && depth > 0 {
            let now = self.tally();
            self.hearsay.set_out(now);
        } else if self.boss_roused() {
            self.hearsay.trip.fled = true;
        }
        // Keep the level being left, monsters, loot and all, for the way back.
        let town = map::generate(0, &mut Rng::new(self.town_seed));
        let left = std::mem::replace(&mut self.map, town);
        if below > 0 {
            let monsters = self.actors.drain(1..).filter(|a| a.alive).collect();
            let items = std::mem::take(&mut self.items);
            let remains = std::mem::take(&mut self.remains);
            self.levels.insert(below, Level { map: left, monsters, items, remains });
        } else {
            self.town_curios = std::mem::take(&mut self.items);
            self.town_curios.retain(|it| matches!(it.kind, ItemKind::Curio(_)));
        }
        self.remains.clear();
        self.actors.truncate(1);
        self.items.clear();
        let fresh = depth > 0 && !self.levels.contains_key(&depth);
        self.depth = depth;
        self.deepest = self.deepest.max(depth);
        if depth >= notebook::DRY_DESCENT_DEPTH && self.potions_drunk == 0 {
            self.events.push(Event::Feat(Feat::DryDescent));
        }
        self.npcs.clear();
        self.walkers.clear();
        self.ground_floor = None;
        self.stride = None;
        if depth > 0 {
            match self.levels.remove(&depth) {
                Some(level) => {
                    self.map = level.map;
                    self.items = level.items;
                    self.remains = level.remains;
                    self.actors.extend(level.monsters);
                    self.settle_returning_monsters();
                }
                None => {
                    // A daily descent lays each level out from the day's seed alone, whatever
                    // the dice have done so far, so everyone gets the same dungeon.
                    let level_rng =
                        self.daily.map(|_| Rng::new(self.town_seed ^ (depth as u64).wrapping_mul(LEVEL_SEED)));
                    let run_rng = level_rng.map(|r| std::mem::replace(&mut self.rng, r));
                    let mut brief = self.night().brief(self.town_seed, depth);
                    if let Some(shape) = self.shape.filter(|&s| shape_fits(s, depth).is_ok()) {
                        brief.shape = shape;
                    }
                    self.map = map::generate_to(&brief, depth, &mut self.rng);
                    self.populate();
                    if depth == WELL_DEPTH {
                        self.lay_well_foot();
                    }
                    if let Some(run_rng) = run_rng {
                        self.rng = run_rng;
                    }
                }
            }
        } else {
            self.town_visits += 1;
            self.items = std::mem::take(&mut self.town_curios);
            self.bounty_arrival();
            if below > 0 {
                self.weigh_trip();
            }
            if self.well_drained {
                let well = self.map.well;
                self.map.set(well, Tile::Well);
            }
            map::restore_town(&mut self.map, &self.fund);
            self.spawn_townsfolk();
            for id in std::mem::take(&mut self.news) {
                if let Some(duty) = duties::Duty::from_id(&id) {
                    self.log(duty.def().news, SKYBLUE);
                }
            }
            if self.has(QUEST.boss.slain) && !self.has(QUEST.relic.found) {
                self.log(lore::NEWS_WARDEN, SKYBLUE);
            }
        }
        let at = match (depth, arrival) {
            (0, Arrival::Ladder) => self.map.start,
            (0, Arrival::Rope) => self.map.well + ivec2(0, 1),
            (0, _) => self.map.exit + ivec2(0, 1),
            (_, Arrival::Ladder) => self.map.start,
            (_, Arrival::StairsDown) => self.map.exit,
            (_, Arrival::Rope) => self.map.rope,
        };
        self.lay_clapper();
        self.make_room(at);
        let p = &mut self.actors[0];
        p.pos = at;
        p.draw = at.as_vec2();
        p.bump = Vec2::ZERO;
        self.camera = at.as_vec2();
        self.texts.clear();
        self.particles.clear();
        self.ghosts.clear();
        self.talk = None;
        self.surfacing = None;
        self.flow_origin = ivec2(-1, -1);
        let lines = if self.boss_alive() {
            QUEST.boss.sign.iter().map(|l| l.to_string()).collect()
        } else {
            lore::level_sign(depth)
        };
        self.sign = Sign::place(&self.map, at, lines);
        self.level_start = self.time;
        if fresh {
            self.tell_night();
            self.tell_duty();
        }
        self.refresh_view();
        self.checkpoint = true;
    }

    /// Monsters on a level the player returns to pick up where they were left,
    /// but get the same moment's grace as on a fresh level. The Warden goes back
    /// to its post beside the stair with its wounds closed: it can't be worn down
    /// a trip at a time.
    fn settle_returning_monsters(&mut self) {
        let post = (self.depth == QUEST.boss.depth).then(|| self.boss_post());
        let roused = self.vowed(Vow::WakingChain);
        for i in 1..self.actors.len() {
            if self.actors[i].kind.stats().traits.sentinel
                && let Some(post) = post
                && self.occupant(post).is_none_or(|j| j == i)
            {
                self.actors[i].pos = post;
            }
            let a = &mut self.actors[i];
            if a.kind.stats().traits.sentinel {
                let crush = a.kind.stats().traits.chain.and_then(|c| c.topple).map_or(0, |t| a.max_hp / t.crush);
                a.hp = a.max_hp - crush * a.crushed;
                a.reeling = 0.0;
                a.patient = 0.0;
                a.rage = None;
                a.alert = roused;
            }
            a.draw = a.pos.as_vec2();
            a.bump = Vec2::ZERO;
            a.flash = 0.0;
            a.windup = 0.0;
            a.chain = 0.0;
            a.chain_path.clear();
            a.cleave = 0.0;
            a.cleave_arc.clear();
            a.lob = 0.0;
            a.lay = 0.0;
            a.call = 0.0;
            a.shock = 0.0;
            a.shock_area.clear();
            a.exposed = 0.0;
            a.slowed = 0.0;
            a.cooldown = a.cooldown.max(0.5);
        }
    }

    /// Moves any monster standing on `at` to the nearest free tile, so the
    /// player can arrive there.
    fn make_room(&mut self, at: IVec2) {
        let Some(i) = self.actors.iter().skip(1).position(|a| a.alive && a.pos == at).map(|i| i + 1) else {
            return;
        };
        let dist = self.map.distances(at);
        let spot = (0..dist.len())
            .filter(|&j| dist[j] > 0 && dist[j] != i32::MAX)
            .map(|j| self.map.pos(j))
            .filter(|&p| self.occupant(p).is_none() && self.map.tile(p).walkable() && self.map.tile(p) != Tile::Water)
            .min_by_key(|&p| dist[self.map.idx(p)]);
        if let Some(p) = spot {
            self.actors[i].pos = p;
            self.actors[i].draw = p.as_vec2();
        }
    }

    fn spawn_townsfolk(&mut self) {
        for (who, &home) in self.map.npc_spots.iter().enumerate().take(townsfolk::ALL.len()) {
            let timer = 1.0 + self.folk_rng.f32() * 2.0;
            self.npcs.push(Npc {
                who,
                pos: home,
                draw: home.as_vec2(),
                flip: false,
                stride: 0.0,
                home,
                timer,
                speech: None,
            });
        }
        for (what, kind) in townsfolk::PASSERSBY.iter().enumerate() {
            let at = if kind.grazes {
                self.pasture_spot()
            } else {
                // Each starts at an errand of their own.
                Some(self.map.errands[(what * 3) % self.map.errands.len()])
            };
            let Some(at) = at.filter(|&p| self.npc_at(p).is_none() && self.walker_at(p).is_none()) else { continue };
            let timer = self.folk_rng.f32() * 2.0;
            self.walkers.push(Walker {
                what,
                pos: at,
                draw: at.as_vec2(),
                flip: self.folk_rng.chance(0.5),
                stride: 0.0,
                timer,
                goal: at,
                blocked: 0,
                hush: 0.0,
            });
        }
    }

    /// A free patch of grass in Pell's pasture for a sheep to start on.
    fn pasture_spot(&mut self) -> Option<IVec2> {
        for _ in 0..30 {
            let r = PASTURE + 1;
            let p = self.map.pasture + ivec2(self.folk_rng.range(-PASTURE, r), self.folk_rng.range(-PASTURE, r));
            if self.map.tile(p) == Tile::Grass && self.walker_at(p).is_none() && self.npc_at(p).is_none() {
                return Some(p);
            }
        }
        None
    }

    pub fn light_radius(&self) -> i32 {
        if self.depth == 0 { TOWN_LIGHT } else { FOV_RADIUS }
    }

    pub fn has(&self, m: Milestone) -> bool {
        self.milestones.contains(&m)
    }

    /// Whether Hollowmere has been given everything `r` needs, in this or an earlier
    /// run. This is what the curio and bounty tables gate their entries on
    /// (see `restore::Info::unlocks`).
    pub fn restored(&self, r: Restoration) -> bool {
        self.fund.restored(r)
    }

    /// Takes in what Hollowmere has been given (from the profile) and dresses the
    /// town to match, wherever it is now: underfoot, or below the belfry.
    pub fn set_fund(&mut self, fund: Fund) {
        self.fund = fund;
        match self.ground_floor.as_mut() {
            Some(below) => map::restore_town(&mut below.map, &self.fund),
            None => map::restore_town(&mut self.map, &self.fund),
        }
    }

    /// Gives up to `restore::STEP` gold towards `r`. The work is done when its cost has
    /// been given in full, over as many runs as it takes.
    pub fn donate(&mut self, r: Restoration) -> Result<String, String> {
        let info = r.info();
        let refusal = if self.fund.restored(r) {
            Some("That work is finished.".to_string())
        } else if self.gold <= 0 {
            Some("You have no gold to give.".to_string())
        } else {
            None
        };
        if let Some(refusal) = refusal {
            self.sound(Sfx::Denied);
            return Err(refusal);
        }
        let taken = self.fund.give(r, self.gold.min(restore::STEP));
        self.gold -= taken;
        self.hearsay.spend(self.gold);
        self.fund_changed = true;
        self.sound(Sfx::Purchase);
        if self.fund.restored(r) {
            map::restore_town(&mut self.map, &self.fund);
            self.log(info.done, GOLD);
            self.hearsay.note(Fact::Mended, info.id);
            return Ok(info.done.to_string());
        }
        let text = format!("You give {taken} gold. {} of {} given.", self.fund.given(r), info.cost);
        self.log(text.clone(), GOLD);
        Ok(text)
    }

    fn reach(&mut self, m: Milestone) {
        if !self.has(m) {
            self.milestones.push(m);
        }
    }

    /// Sets the run up as a typical one is on first arriving at `at.depth`: that level, gear,
    /// potions, gold and curios, health full, the Warden laid to rest if the checkpoint is
    /// below its hall. For playing, screenshotting or simulating late fights directly.
    pub fn start_at(&mut self, at: &checkpoint::Checkpoint) {
        if at.depth > QUEST.boss.depth {
            self.reach(QUEST.boss.slain);
        }
        while self.depth < at.depth {
            self.descend();
        }
        self.set_level(at.level);
        self.gold = at.gold;
        self.potions = at.potions.min(self.potion_cap());
        self.weapon = at.weapon;
        self.armor = at.armor;
        let mut rng = Rng::new(self.town_seed ^ 0xC4EC);
        // Walking down has laid curios out on the levels and used up the pool, so pick from the whole
        // table, leaving out those that need Hollowmere restored.
        let mut pool: Vec<CurioId> = curio::ALL
            .iter()
            .filter(|c| c.live && c.curse.is_none() && c.unlocked_by.is_none())
            .map(|c| c.id)
            .collect();
        while self.curios.len() < at.curios && !pool.is_empty() {
            let id = pool.remove(rng.range(0, pool.len() as i32) as usize);
            self.curios.push(id);
        }
        // Walking down was only the set-up: no feats, hints, banners or log lines from it.
        self.events.clear();
        self.toast = None;
        self.banner = None;
        self.messages.clear();
        self.log(format!("Kit \"{}\": {}.", at.name, at.blurb), SKYBLUE);
    }

    /// Makes the lamplighter `level`, with the health and strength the class has grown to by then, at full health
    /// and with no experience towards the next.
    pub fn set_level(&mut self, level: i32) {
        let grow = &self.class().start;
        let (hp, atk, hp_per, atk_per) = (grow.hp, grow.atk, grow.hp_per_level, grow.atk_per_level);
        let gained = level - 1;
        self.level = level;
        self.xp = 0;
        let p = &mut self.actors[0];
        p.max_hp = hp + hp_per * gained;
        p.hp = p.max_hp;
        p.atk = (atk.0 + atk_per * gained, atk.1 + atk_per * gained);
    }

    /// Goes down to the boss's hall and stands a few paces from the boss, in the
    /// open where its chain can reach (for `--warden` screenshots).
    pub fn meet_boss(&mut self) {
        while self.depth < QUEST.boss.depth {
            self.descend();
        }
        let Some(w) = self.actors.iter().position(|a| a.kind == QUEST.boss.monster) else { return };
        let post = self.actors[w].pos;
        let reach = self.actors[w].kind.stats().traits.chain.map_or(4, |c| c.reach);
        let spot = (0..self.map.tiles.len())
            .map(|i| self.map.pos(i))
            .filter(|&p| self.map.in_hall(p) && self.map.tile(p) == Tile::Floor && (p - post).abs().max_element() == 4)
            .find(|&p| self.chain_path(post, p, reach).contains(&p));
        if let Some(p) = spot {
            let player = &mut self.actors[0];
            player.pos = p;
            player.draw = p.as_vec2();
            self.camera = p.as_vec2();
            self.refresh_view();
        }
    }

    /// Goes down to the first crypt level with a cracked wall and stands before it,
    /// after `hits` blows, the wall broken open if that is enough (for `--secret` screenshots).
    pub fn peek_at_secret(&mut self, hits: u8) {
        while self.map.secrets.is_empty() && self.depth < map::LAST_CRYPT {
            self.descend();
        }
        let Some(s) = self.map.secrets.first_mut() else { return };
        let (wall, at) = (s.pos, s.pos + ivec2(0, 1));
        s.hits = hits.min(map::SECRET_BLOWS - 1);
        self.arrive(at);
        if hits >= map::SECRET_BLOWS {
            self.strike_wall(wall, ivec2(0, -1));
        }
    }

    /// Hands the lamplighter a full pouch, with one more curio lying underfoot for
    /// a choice (for `--curios` screenshots).
    pub fn show_curios(&mut self) {
        let mut found = curio::ALL.iter().filter(|c| c.live && c.curse.is_none()).map(|c| c.id);
        self.curios = found.by_ref().take(curio::MAX_CARRIED).collect();
        self.curios_found = self.curios.clone();
        if let Some(id) = found.next() {
            let pos = self.actors[0].pos;
            self.items.push(Item { kind: ItemKind::Curio(id), pos });
        }
    }

    /// Hands the lamplighter an ordinary curio and a cursed one, with another cursed one
    /// underfoot to take or leave (for `--curios cursed` screenshots).
    pub fn show_cursed_curios(&mut self) {
        let mut cursed = curio::ALL.iter().filter(|c| c.curse.is_some()).map(|c| c.id);
        self.curios = cursed.next().into_iter().chain([CurioId::CloversCollar]).collect();
        self.curios_found = self.curios.clone();
        if let Some(id) = cursed.next() {
            let pos = self.actors[0].pos;
            self.items.push(Item { kind: ItemKind::Curio(id), pos });
        }
    }

    /// Goes down to the first level with a walled-up monster closet and stands before
    /// its wall, which comes down at the next update (for `--closet` screenshots).
    pub fn peek_into_closet(&mut self) {
        while self.map.ambushes.is_empty() && self.depth < 12 {
            self.descend();
        }
        if let Some(p) = self.map.ambushes.first().map(|a| a.front[a.front.len() / 2]) {
            let player = &mut self.actors[0];
            player.pos = p;
            player.draw = p.as_vec2();
            self.camera = p.as_vec2();
            self.refresh_view();
        }
    }

    /// Surrounds the lamplighter with monsters about to strike and raises the
    /// flare, then lets the burst play on a moment, going down first if in town
    /// (for `--flare` screenshots).
    pub fn stage_flare(&mut self) {
        if self.depth == 0 {
            self.descend();
        }
        self.actors.truncate(1);
        let p = self.actors[0].pos;
        let kinds = [Kind::Goblin, Kind::Rat, Kind::Skeleton, Kind::Goblin, Kind::Rat];
        let spots = DIRS8.into_iter().filter(|&d| self.map.can_step(p, d) && self.occupant(p + d).is_none());
        for (d, kind) in spots.zip(kinds).collect::<Vec<_>>() {
            let mut a = Actor::new(kind, p + d, self.depth);
            a.alert = true;
            a.cooldown = 0.0;
            a.windup = kind.stats().windup * 0.6;
            a.windup_dir = -d;
            self.actors.push(a);
        }
        self.camera = p.as_vec2();
        self.refresh_view();
        self.update(1.0 / 60.0, &Input { flare: true, ..Default::default() });
        for _ in 0..8 {
            self.update(1.0 / 60.0, &Input::default());
        }
    }

    /// Stands in the middle of the `n`th haunt of the current level, wrapping
    /// round, and says whose it is (for `--haunt` screenshots). Returns false
    /// if the level has none.
    pub fn visit_haunt(&mut self, n: usize) -> bool {
        if self.map.haunts.is_empty() {
            return false;
        }
        let (min, size, haunt) = self.map.haunts[n % self.map.haunts.len()];
        let mid = min + size / 2;
        let spot = (0..size.x.max(size.y))
            .flat_map(|r| (-r..=r).flat_map(move |dy| (-r..=r).map(move |dx| mid + ivec2(dx, dy))))
            .find(|&p| self.map.tile(p) == Tile::Floor && self.occupant(p).is_none());
        println!("haunt {n} of {}: {haunt:?} at {mid}", self.map.haunts.len());
        if let Some(p) = spot {
            self.arrive(p);
        }
        spot.is_some()
    }

    /// Goes down to where `kind` is found, clears the level, and stands the player in
    /// the open 5 paces from one of them, roused and ready, then lets the first
    /// moment pass so it has begun its first lob or egg-sac (for `--slag` and
    /// `--brood` screenshots).
    pub fn face_deep_monster(&mut self, kind: Kind) {
        while self.depth < kind.stats().native_depth().expect("a deep creature") {
            self.descend();
        }
        self.actors.truncate(1);
        let open = |g: &Game, q: IVec2| g.map.tile(q) == Tile::Floor && DIRS8.iter().all(|&d| g.map.can_step(q, d));
        let spot = (0..self.map.tiles.len()).map(|i| self.map.pos(i)).find(|&q| {
            let far = q + ivec2(5, 0);
            open(self, q) && open(self, far) && self.map.clear_line(q, far)
        });
        let Some(me) = spot else { return };
        let player = &mut self.actors[0];
        player.pos = me;
        player.draw = me.as_vec2();
        self.camera = me.as_vec2();
        let mut a = Actor::new(kind, me + ivec2(5, 0), self.depth);
        a.alert = true;
        a.lob_ready = 0.0;
        a.lay_ready = 0.0;
        a.cooldown = 0.0;
        self.actors.push(a);
        self.refresh_view();
        self.update(1.0 / 60.0, &Input::default());
    }

    /// Dev flag `--lake`: descend to the first level with an eel, and stand on the
    /// shore a few paces from it. With `shock`, wade out instead and hold the
    /// moment the eel is half way through charging a shock.
    pub fn meet_eel(&mut self, shock: bool) {
        while !self.actors.iter().any(|a| a.kind == Kind::Eel) && self.depth < 12 {
            self.descend();
        }
        let Some(e) = self.actors.iter().position(|a| a.kind == Kind::Eel) else { return };
        let eel = self.actors[e].pos;
        let body = self.map.water_body(eel);
        let spot = if shock {
            let wade = body.iter().copied().filter(|&p| (p - eel).abs().max_element() >= 2);
            wade.min_by_key(|&p| (p - eel).length_squared())
        } else {
            let shore = |p: IVec2| self.map.tile(p) == Tile::Floor || self.map.tile(p) == Tile::Grass;
            let ring = (0..self.map.tiles.len()).map(|i| self.map.pos(i)).filter(|&p| shore(p));
            ring.filter(|&p| (p - eel).abs().max_element() >= 4).min_by_key(|&p| (p - eel).length_squared())
        };
        let Some(at) = spot else { return };
        self.arrive(at);
        if shock {
            self.surface(e);
            self.actors[e].shock_ready = 0.0;
            self.charge_shock(e);
            self.actors[e].shock = Kind::Eel.stats().traits.shock.map_or(0.0, |c| c.windup) * 0.55;
        }
    }

    /// Goes down to the first level with a shut door and stands a pace in front
    /// of it, with a patroller on the far side (for `--door` screenshots).
    pub fn peek_at_door(&mut self) {
        let shut = |g: &Game| g.map.doors.iter().any(|d| g.map.tile(d.pos) == Tile::Door);
        while !shut(self) && self.depth < map::LAST_CRYPT {
            self.descend();
        }
        let Some(door) = self.map.doors.iter().map(|d| d.pos).find(|&p| self.map.tile(p) == Tile::Door) else {
            return;
        };
        let ways: Vec<IVec2> = DIRS8[..4].iter().copied().filter(|&d| self.map.tile(door + d).walkable()).collect();
        let Some(&d) = ways.iter().find(|&&d| ways.contains(&-d)) else { return };
        let (me, them) = (door - d * 2, door + d * 2);
        for (i, &at) in [me, them].iter().enumerate() {
            if !self.map.tile(at).walkable() {
                return;
            }
            if i == 0 {
                let player = &mut self.actors[0];
                player.pos = at;
                player.draw = at.as_vec2();
                self.camera = at.as_vec2();
            } else if self.occupant(at).is_none() {
                let mut a = Actor::new(Kind::Goblin, at, self.depth);
                a.patrol = true;
                a.cooldown = 30.0;
                self.actors.push(a);
            }
        }
        self.refresh_view();
    }

    /// Sets up a clash for screenshots: a `name` beside the player, caught at a
    /// `stage` of it: `hit` or `kill` (the blow has just landed and the moment is
    /// held), `windup` or `glint` (the monster is drawing back to strike), or
    /// `remains` (it was killed a couple of seconds ago).
    pub fn stage_clash(&mut self, name: &str, stage: &str) {
        let Some(kind) = Kind::all().find(|k| k.stats().name == name && *k != Kind::Player) else { return };
        let from = self.actors[0].pos;
        let Some(d) = std::iter::once(ivec2(1, 0))
            .chain(DIRS8)
            .find(|&d| self.map.can_step(from, d) && self.occupant(from + d).is_none())
        else {
            return;
        };
        let mut m = Actor::new(kind, from + d, self.depth);
        m.alert = true;
        m.flip = d.x < 0;
        match stage {
            "hit" => m.hp = 99,
            "kill" | "remains" => m.hp = 1,
            "windup" | "glint" => {
                let windup = kind.stats().windup;
                m.windup = if stage == "glint" { windup * 0.06 } else { windup * 0.5 };
                m.windup_dir = -d;
                m.flip = d.x > 0;
            }
            _ => return,
        }
        self.actors.push(m);
        let i = self.actors.len() - 1;
        if matches!(stage, "hit" | "kill" | "remains") {
            self.attack(0, i);
            self.actors.retain(|a| a.alive);
        }
        if stage == "remains" {
            // Whatever it dropped would hide them.
            self.items.retain(|it| it.pos != from + d);
            for _ in 0..120 {
                self.update(1.0 / 60.0, &Input::default());
            }
        } else {
            // Hold the moment.
            self.hitstop = f32::MAX;
        }
    }

    /// Goes down to the first level with braziers and stands beside the first
    /// of them, having lit every one if `lit` (for `--brazier` screenshots).
    pub fn peek_at_brazier(&mut self, lit: bool, far: bool) {
        while self.map.braziers.is_empty() && self.depth < 12 {
            self.descend();
        }
        if lit {
            for b in self.map.braziers.clone() {
                self.map.set_decor(b, map::Decor::BrazierLit);
            }
        }
        let Some(&b) = self.map.braziers.first() else { return };
        if far {
            // Five or so tiles off, in its sight, to see the pool of light it casts.
            let spot = (0..self.map.tiles.len()).map(|i| self.map.pos(i)).find(|&p| {
                let d = (p - b).abs().max_element();
                (5..=6).contains(&d) && self.map.tile(p) == Tile::Floor && self.map.clear_line(b, p)
            });
            if let Some(p) = spot {
                let player = &mut self.actors[0];
                player.pos = p;
                player.draw = p.as_vec2();
                self.camera = p.as_vec2();
                self.refresh_view();
                return;
            }
        }
        self.stand_beside(b);
    }

    /// Goes down to the Black Hollows and stands beside the nearest ember crack
    /// to the way in (for `--embers` screenshots).
    pub fn peek_at_embers(&mut self) {
        while self.depth < map::HOLLOWS_DEPTH {
            self.descend();
        }
        let start = self.map.start;
        let near = (0..self.map.tiles.len())
            .map(|i| self.map.pos(i))
            .filter(|&p| self.map.decor(p) == map::Decor::Embers)
            .min_by_key(|&p| (p - start).length_squared());
        if let Some(p) = near {
            self.stand_beside(p);
        }
    }

    /// Puts the player on the open tile nearest `p` that is not `p` itself.
    fn stand_beside(&mut self, p: IVec2) {
        let spot = DIRS8.into_iter().map(|d| p + d).find(|&q| {
            self.map.tile(q).walkable() && self.map.decor(q) != map::Decor::Embers && self.occupant(q).is_none()
        });
        if let Some(q) = spot {
            let player = &mut self.actors[0];
            player.pos = q;
            player.draw = q.as_vec2();
            self.camera = q.as_vec2();
            self.refresh_view();
        }
    }

    /// Goes down to the first level with a torn page lying in its shrine and stands
    /// a few paces from it (for `--page` screenshots).
    pub fn peek_at_page(&mut self) {
        let page = |g: &Game| g.items.iter().find(|it| it.kind == ItemKind::Page).map(|it| it.pos);
        while page(self).is_none() && self.depth < map::LAST_CRYPT {
            self.descend();
        }
        let Some(at) = page(self) else { return };
        let spot = (0..self.map.tiles.len())
            .map(|i| self.map.pos(i))
            .filter(|&p| self.map.tile(p) == Tile::Floor && (p - at).abs().max_element() == 3)
            .min_by_key(|&p| (p - at).length_squared());
        if let Some(p) = spot {
            let player = &mut self.actors[0];
            player.pos = p;
            player.draw = p.as_vec2();
            self.camera = p.as_vec2();
            self.refresh_view();
        }
    }

    /// Whether the quest's boss still stands on this level.
    pub fn boss_alive(&self) -> bool {
        self.actors.iter().any(|a| a.alive && a.kind == QUEST.boss.monster)
    }

    /// The boss's post: a reachable tile beside the stair down on its level,
    /// facing into its hall.
    fn boss_post(&self) -> IVec2 {
        let dist = self.map.distances(self.map.start);
        let exit = self.map.exit;
        let middle = self.map.hall.map_or(exit, |(min, size)| min + size / 2);
        DIRS8
            .into_iter()
            .map(|d| exit + d)
            .filter(|&p| {
                self.map.tile(p).walkable()
                    && !matches!(self.map.tile(p), Tile::StairsUp | Tile::Rope)
                    && dist[self.map.idx(p)] != i32::MAX
            })
            .min_by_key(|&p| (p - middle).length_squared())
            .unwrap_or(exit)
    }

    fn populate(&mut self) {
        let dist = self.map.distances(self.map.start);
        let boss_here = self.depth == QUEST.boss.depth && !self.has(QUEST.boss.slain);
        if boss_here {
            // The boss keeps the door: it stands beside the stair down.
            let post = self.boss_post();
            let mut boss = Actor::new(QUEST.boss.monster, post, self.depth);
            boss.alert = self.vowed(Vow::WakingChain);
            self.actors.push(boss);
            self.post_the_undone(post);
        }
        let to_exit = self.map.distances(self.map.exit);
        let signature = self.map.theme.def().signature.as_ref();
        let first_foe = signature.and_then(|sig| sig.first_foe.as_ref());
        // The first foe is one of the level's monsters, placed by hand, not an extra.
        let monsters = roaming_monsters(self.depth) - first_foe.is_some() as i32;
        // Each closet packs in a few more monsters, all of one kind, with a
        // little gold they were sitting on.
        for (n, (min, size)) in self.map.closets.clone().into_iter().enumerate() {
            // The theme's stash is held by its own keepers, and was furnished when the level was cut.
            let stash = signature.and_then(|sig| sig.stash.as_ref()).filter(|_| self.map.stashed == Some(n));
            let kind = stash.map_or_else(|| self.pick_monster(), |stash| stash.keeper);
            if stash.is_none()
                && let Some(haunt) = kind.haunt()
                && self.rng.chance(CLOSET_DRESSED)
                && map::dress_haunt(&mut self.map, &mut self.rng, min, size, haunt)
            {
                self.map.haunts.push((min, size, haunt));
            }
            let mut spots: Vec<IVec2> = (0..size.y).flat_map(|y| (0..size.x).map(move |x| min + ivec2(x, y))).collect();
            // Early on a closet holds a smaller pack, so that a fresh lamplighter who rouses one can win.
            let pack = (size.x * size.y / 2 + 1).min(CLOSET_PACK_BASE + self.depth);
            for _ in 0..pack {
                let p = spots.swap_remove(self.rng.range(0, spots.len() as i32) as usize);
                let mut a = Actor::new(kind, p, self.depth);
                a.lurking = true;
                a.closet = Some(n);
                self.actors.push(a);
            }
            let pos = spots[self.rng.range(0, spots.len() as i32) as usize];
            // A pack that springs out at you sat on a better hoard than one you can see from the door.
            let hoard = if self.map.walled_up(min) { AMBUSH_HOARD } else { 1 };
            let amount = (self.rng.range(5, 15) + self.depth * 4) * hoard;
            self.items.push(Item { kind: ItemKind::Gold(amount), pos });
            for _ in 0..stash.map_or(0, |stash| stash.potions) {
                let at = if spots.is_empty() {
                    pos
                } else {
                    spots.swap_remove(self.rng.range(0, spots.len() as i32) as usize)
                };
                self.items.push(Item { kind: ItemKind::Potion, pos: at });
            }
        }
        if let Some(foe) = first_foe {
            self.place_first_foe(foe, &dist);
        }
        if let Some(sig) = signature {
            self.lay_purse(sig.purse, &dist);
        }
        // Those who could be anywhere, from whom the night's encounters are cast.
        let mut roamers = Vec::new();
        for n in 0..monsters {
            // Some keep watch near the way down, so it can't be reached unopposed.
            let guard = n < monsters / GUARD_SHARE;
            let mut spot = self.free_tile(&dist, 7);
            for _ in 0..40 {
                match spot {
                    Some(p) if guard && to_exit[self.map.idx(p)] > GUARD_RANGE => spot = self.free_tile(&dist, 7),
                    _ => break,
                }
            }
            // Only the guards keep watch in the boss's hall; the rest roam elsewhere.
            for _ in 0..80 {
                match spot {
                    Some(p) if !guard && self.map.in_hall(p) => spot = self.free_tile(&dist, 7),
                    _ => break,
                }
            }
            if !guard && spot.is_some_and(|p| self.map.in_hall(p)) {
                spot = None;
            }
            if let Some(p) = spot {
                let kind = self.pick_monster_at(p);
                let mut a = Actor::new(kind, p, self.depth);
                // Some of those who roam walk a round instead.
                a.patrol = !guard && self.rng.chance(PATROL_SHARE);
                if !guard {
                    roamers.push(self.actors.len());
                }
                self.actors.push(a);
            }
        }
        self.populate_lakes(&dist);
        self.populate_deep(&dist);
        for _ in 0..self.rng.range(1, 4) {
            if !self.rng.chance(POTION_RATE) {
                continue;
            }
            if let Some(pos) = self.quiet_tile(&dist).or_else(|| self.free_tile(&dist, 3)) {
                self.items.push(Item { kind: ItemKind::Potion, pos });
            }
        }
        self.place_page();
        self.stock_hideaways();
        self.stage_night(roamers, &dist);
        // The floor's gold goes first to the rooms with nothing else in them, in as many heaps as that takes.
        let heaps = self.rng.range(3, 8);
        let mut gold: i32 = (0..heaps).map(|_| self.rng.range(1, 6) + self.depth * 2).sum();
        let mut left = heaps.max((self.quiet_rooms().len() as i32).min(gold));
        while left > 0 {
            // An even share, give or take.
            let share = gold / left;
            let amount = if left == 1 { gold } else { (share + self.rng.range(-share / 3, share / 3 + 1)).max(1) };
            if let Some(pos) = self.quiet_tile(&dist).or_else(|| self.free_tile(&dist, 3)) {
                self.items.push(Item { kind: ItemKind::Gold(amount), pos });
            }
            gold -= amount;
            left -= 1;
        }
        self.lay_duty(&dist);
    }

    /// Stands the theme's first foe on the straight way from the ladder to the stair, about
    /// `foe.away` steps along, awake and on the move so that the first fight finds the lamplighter.
    fn place_first_foe(&mut self, foe: &crate::content::themes::FirstFoe, dist: &[i32]) {
        let near = |p: &IVec2| (dist[self.map.idx(*p)] - foe.away).abs();
        let spot = self
            .map
            .route(dist)
            .into_iter()
            .filter(|p| near(p) <= FIRST_FOE_SLACK && self.map.tile(*p) == Tile::Floor)
            .filter(|&p| {
                !self.map.in_closet(p) && self.occupant(p).is_none() && !self.items.iter().any(|it| it.pos == p)
            })
            .min_by_key(near);
        if let Some(p) = spot {
            self.actors.push(Actor::new(foe.kind, p, self.depth));
        }
    }

    /// Leaves a purse of gold in the arrival room, in sight of the ladder.
    fn lay_purse(&mut self, (least, most): (i32, i32), dist: &[i32]) {
        let Some(&(min, size)) = self.map.rooms.first() else { return };
        let spots: Vec<IVec2> = (0..size.y)
            .flat_map(|y| (0..size.x).map(move |x| min + ivec2(x, y)))
            .filter(|&p| {
                let reach = (p - self.map.start).abs().max_element();
                (2..=PURSE_REACH).contains(&reach)
                    && dist[self.map.idx(p)] != i32::MAX
                    && self.map.tile(p) == Tile::Floor
                    && !self.map.decor(p).blocks()
                    && self.occupant(p).is_none()
                    && !self.items.iter().any(|it| it.pos == p)
            })
            .collect();
        if !spots.is_empty() {
            let pos = spots[self.rng.range(0, spots.len() as i32) as usize];
            let amount = self.rng.range(least, most + 1) + self.depth * 2;
            self.items.push(Item { kind: ItemKind::Gold(amount), pos });
        }
    }

    /// Curios among the gold in some monster closets, and the caches behind cracked
    /// walls: gold, and now and then a curio besides. Rolled from a stream of their
    /// own, so they leave the rest of what the level holds as it was.
    fn stock_hideaways(&mut self) {
        let mut rng = Rng::new(self.town_seed ^ (self.depth as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xC0DE);
        for (min, size) in self.map.closets.clone() {
            if !rng.chance(CLOSET_CURIO) {
                continue;
            }
            let inside = |p: IVec2| p.cmpge(min).all() && p.cmplt(min + size).all();
            let gold = self.items.iter().find(|it| inside(it.pos)).map(|it| it.pos);
            if let Some(id) = self.roll_curio(&mut rng) {
                self.items.push(Item { kind: ItemKind::Curio(id), pos: gold.unwrap_or(min) });
            }
        }
        for secret in self.map.secrets.clone() {
            let curio = if rng.chance(CACHE_CURIO) { self.roll_curio(&mut rng) } else { None };
            for (k, &pos) in secret.cache.iter().enumerate() {
                let kind = match curio {
                    Some(id) if k == 0 => ItemKind::Curio(id),
                    _ => ItemKind::Gold(rng.range(8, 20) + self.depth * 5),
                };
                self.items.push(Item { kind, pos });
            }
        }
    }

    // -------------------------------------------------------------- curios

    pub fn has_curio(&self, id: CurioId) -> bool {
        self.curios.contains(&id)
    }

    /// Picks a curio that hasn't turned up yet this run, from those that can, and
    /// counts it as found. None once the pool is dry. Curios are never sold, so
    /// this is the only way one comes into the world: whatever hands them out
    /// (closets, caches, bounties) draws from here, with a stream of its own.
    ///
    /// A daily descent ignores what has been found, as it does for torn pages, so
    /// everyone's dungeon holds the same curios whatever order they met them in.
    ///
    /// Now and then (`curio::CURSED_SHARE`) it is a cursed one.
    pub fn roll_curio(&mut self, rng: &mut Rng) -> Option<CurioId> {
        // Decided on dice of its own, so the ordinary finds fall as they would without it.
        let mut fate = rng.fork(0xC0_25ED);
        if fate.chance(curio::CURSED_SHARE)
            && let Some(id) = self.draw_curio(&mut fate, true)
        {
            rng.next_u64();
            return Some(id);
        }
        self.draw_curio(rng, false).or_else(|| {
            // Roll on, so a dry pool can still come up cursed another time.
            rng.next_u64();
            None
        })
    }

    /// Draws from the cursed curios left to find, or from the ordinary ones.
    fn draw_curio(&mut self, rng: &mut Rng, cursed: bool) -> Option<CurioId> {
        let fresh = |id: CurioId| self.daily.is_some() || !self.curios_found.contains(&id);
        let open = |c: &curio::Curio| match c.unlocked_by {
            None => true,
            Some(r) => self.daily.is_none() && self.restored(r),
        };
        let pool: Vec<CurioId> = curio::ALL
            .iter()
            .filter(|c| c.live && c.curse.is_some() == cursed && open(c) && fresh(c.id))
            .map(|c| c.id)
            .collect();
        if pool.is_empty() {
            return None;
        }
        let id = pool[rng.range(0, pool.len() as i32) as usize];
        self.curios_found.push(id);
        Some(id)
    }

    /// Whether Pell's lucky fleece can still spare the lamplighter on this level.
    pub fn fleece_ready(&self) -> bool {
        self.has_curio(CurioId::PellsFleece) && !self.fleece_spent.contains(&self.depth)
    }

    /// Takes up a curio the pouch has room for.
    fn take_curio(&mut self, id: CurioId) {
        self.curios.push(id);
        if !self.curios_found.contains(&id) {
            self.curios_found.push(id);
        }
        self.curios_laid.retain(|&l| l != id);
        self.records.note_curio(id);
        self.hearsay.trip.found = Some(id.key());
        let c = id.curio();
        self.sound(Sfx::Curio);
        self.float_text(self.actors[0].draw, c.name, PURPLE);
        self.log(format!("You take {}: {}", c.name, c.blurb), PURPLE);
        self.events.push(Event::Hint(Hint::Trinket));
        if let Some(cost) = c.curse {
            self.log(format!("It is cursed. {cost}"), RED);
        }
    }

    /// Whether the pouch has room for another curio.
    pub fn pouch_has_room(&self) -> bool {
        self.curios.len() < curio::MAX_CARRIED
    }

    /// Whether `id` is carried and can be put down here: a cursed one never can, and
    /// the belfry has nowhere to leave one.
    pub fn can_drop(&self, id: CurioId) -> bool {
        self.has_curio(id) && !id.cursed() && !self.in_belfry() && !self.dead
    }

    /// Puts a carried curio down, underfoot or on the nearest clear tile beside. It stays
    /// where it lies, and is offered rather than picked up when next stepped on.
    pub fn drop_curio(&mut self, id: CurioId) {
        if !self.can_drop(id) {
            self.sound(Sfx::Denied);
            return;
        }
        let here = self.actors[0].pos;
        let clear = |p: IVec2| {
            matches!(self.map.tile(p), Tile::Floor | Tile::Grass | Tile::Wood)
                && self.items.iter().all(|it| it.pos != p)
                && self.npc_at(p).is_none()
        };
        let beside = DIRS8.into_iter().filter(|&d| self.map.can_step(here, d)).map(|d| here + d);
        let pos = std::iter::once(here).chain(beside).find(|&p| clear(p)).unwrap_or(here);
        self.curios.retain(|&c| c != id);
        self.lay_curio(id);
        self.items.push(Item { kind: ItemKind::Curio(id), pos });
        self.update_offer();
        self.sound(Sfx::Curio);
        self.log(format!("You put {} down.", id.curio().name), PURPLE);
    }

    /// Notes a curio as put down on purpose.
    fn lay_curio(&mut self, id: CurioId) {
        if !self.curios_laid.contains(&id) {
            self.curios_laid.push(id);
        }
        if !self.curios_seen.contains(&id) {
            self.curios_seen.push(id);
        }
    }

    /// The curios to review on the trinkets page: those carried, then those seen lying
    /// about this run (this level's first), then any others met in this run or before.
    pub fn known_curios(&self) -> Vec<(CurioId, Whereabouts)> {
        let lying = |id: CurioId| {
            let holds = |items: &[Item]| items.iter().any(|it| it.kind == ItemKind::Curio(id));
            let below = self.levels.iter().find(|(_, l)| holds(&l.items)).map(|(&depth, _)| depth);
            holds(&self.items).then_some(self.depth).or(below).or(holds(&self.town_curios).then_some(0))
        };
        let mut known: Vec<_> = self.curios.iter().map(|&id| (id, Whereabouts::Carried)).collect();
        for id in curio::ALL.iter().map(|c| c.id).filter(|&id| !self.has_curio(id)) {
            match lying(id).filter(|_| self.curios_seen.contains(&id)) {
                Some(depth) => known.push((id, Whereabouts::Lying(depth))),
                None if self.records.has_curio(id) || self.curios_seen.contains(&id) => {
                    known.push((id, Whereabouts::Known))
                }
                None => {}
            }
        }
        known.sort_by_key(|&(_, at)| match at {
            Whereabouts::Carried => (0, 0),
            Whereabouts::Lying(depth) => (1, (depth - self.depth).abs()),
            Whereabouts::Known => (2, 0),
        });
        known
    }

    /// Works out whether a curio underfoot is waiting on a choice.
    fn update_offer(&mut self) {
        let pos = self.actors[0].pos;
        self.offer = self.items.iter().find_map(|it| match it.kind {
            ItemKind::Curio(id) if it.pos == pos && !self.has_curio(id) => Some(id),
            _ => None,
        });
    }

    /// Takes the curio on offer into a pouch with room for it.
    fn take_offer(&mut self) {
        let Some(id) = self.offer else { return };
        let pos = self.actors[0].pos;
        if let Some(i) = self.items.iter().position(|it| it.pos == pos && it.kind == ItemKind::Curio(id)) {
            self.items.swap_remove(i);
            self.take_curio(id);
        }
        self.update_offer();
    }

    /// Leaves carried curio `k` on the ground and takes the one underfoot in its
    /// place; the one left behind can be swapped back while it's underfoot.
    fn swap_curio(&mut self, k: usize) {
        let pos = self.actors[0].pos;
        let (Some(new), Some(&held)) = (self.offer, self.curios.get(k)) else { return };
        let Some(i) = self.items.iter().position(|it| it.pos == pos && it.kind == ItemKind::Curio(new)) else {
            return;
        };
        if held.cursed() {
            self.sound(Sfx::Denied);
            self.log(format!("{} is cursed: it won't be left behind.", held.curio().name), RED);
            return;
        }
        let old = std::mem::replace(&mut self.curios[k], new);
        self.items[i].kind = ItemKind::Curio(old);
        self.curios_laid.retain(|&l| l != new);
        self.lay_curio(old);
        self.records.note_curio(new);
        self.sound(Sfx::Curio);
        self.log(format!("You leave {} behind and take {}.", old.curio().name, new.curio().name), PURPLE);
    }

    /// Sets the creatures that live in water in the lakes (see `Lair`). A lake that
    /// is big enough holds one, and a very big one more; a lair is the creature's
    /// to leave as it likes, so none starts within a few steps of the player's arrival.
    fn populate_lakes(&mut self, dist: &[i32]) {
        for kind in Kind::all() {
            let Some(lair) = kind.stats().lair.filter(|l| self.depth >= l.min_depth) else { continue };
            let chance = if self.depth <= lair.until { lair.often } else { lair.seldom };
            for body in self.map.water_bodies() {
                if body.len() < lair.min_water {
                    continue;
                }
                for _ in 0..1 + (body.len() / lair.per_tiles).min(lair.more) {
                    if !self.rng.chance(chance) {
                        continue;
                    }
                    let spots: Vec<IVec2> = body
                        .iter()
                        .copied()
                        .filter(|&p| dist[self.map.idx(p)] >= lair.away && self.occupant(p).is_none())
                        .collect();
                    if spots.is_empty() {
                        continue;
                    }
                    let at = spots[self.rng.range(0, spots.len() as i32) as usize];
                    self.actors.push(Actor::new(kind, at, self.depth));
                }
            }
        }
    }

    /// Adds the creatures that live deep down (see `Deep`), roaming where the rest do, on top
    /// of the level's usual lot.
    fn populate_deep(&mut self, dist: &[i32]) {
        for kind in Kind::all() {
            let Some(deep) = kind.stats().deep.filter(|d| self.depth >= d.min_depth) else { continue };
            for _ in 0..deep.base + (self.depth - deep.min_depth) / deep.step {
                let Some(p) = self.free_tile(dist, 7) else { continue };
                if !self.map.in_hall(p) {
                    self.actors.push(Actor::new(kind, p, self.depth));
                }
            }
        }
    }

    /// A random reachable, unoccupied tile at least `min_dist` steps from the start.
    fn free_tile(&mut self, dist: &[i32], min_dist: i32) -> Option<IVec2> {
        for _ in 0..300 {
            let p = ivec2(self.rng.range(0, self.map.w), self.rng.range(0, self.map.h));
            let d = dist[self.map.idx(p)];
            let tile = self.map.tile(p);
            if d != i32::MAX
                && d >= min_dist
                && !matches!(tile, Tile::Stairs | Tile::StairsUp | Tile::Rope | Tile::Door | Tile::OpenDoor)
                && !self.map.in_closet(p)
                && self.occupant(p).is_none()
                && !self.items.iter().any(|it| it.pos == p)
            {
                return Some(p);
            }
        }
        None
    }

    /// Reachable open floor, away from the ways in where there is any, in one of the rooms that hold nothing yet.
    fn quiet_tile(&mut self, dist: &[i32]) -> Option<IVec2> {
        let rooms = self.quiet_rooms();
        if rooms.is_empty() {
            return None;
        }
        let first = self.rng.range(0, rooms.len() as i32) as usize;
        // A room may have no floor to spare, flooded or full of furniture; then the next will do.
        let (min, size) = (0..rooms.len())
            .map(|n| rooms[(first + n) % rooms.len()])
            .find(|r| (0..r.1.x * r.1.y).any(|n| self.spare(r.0 + ivec2(n % r.1.x, n / r.1.x), dist)))?;
        let spots: Vec<IVec2> = (0..size.x * size.y)
            .map(|n| min + ivec2(n % size.x, n / size.x))
            .filter(|&p| self.spare(p, dist))
            .collect();
        let deep = spots.iter().map(|&p| dist[self.map.idx(p)]).max()?;
        let far: Vec<IVec2> = spots.into_iter().filter(|&p| dist[self.map.idx(p)] >= deep - QUIET_DEEP).collect();
        Some(far[self.rng.range(0, far.len() as i32) as usize])
    }

    /// Whether something can be left lying at `p`: bare, dry, reachable floor with nothing on it.
    fn spare(&self, p: IVec2, dist: &[i32]) -> bool {
        self.map.tile(p) == Tile::Floor
            && self.map.open(p)
            && dist[self.map.idx(p)] != i32::MAX
            && !self.map.in_closet(p)
            && self.occupant(p).is_none()
            && !self.items.iter().any(|it| it.pos == p)
    }

    /// The rooms (in a cave, the roomy parts) that hold nothing to find or to fight as the level stands: no creature,
    /// thing, brazier or chest in them, and nobody's haunt.
    fn quiet_rooms(&self) -> Vec<(IVec2, IVec2)> {
        let m = &self.map;
        let rooms: Vec<(IVec2, IVec2)> =
            if m.rooms.is_empty() { m.places.iter().map(|p| (p.min, p.size)).collect() } else { m.rooms.clone() };
        let is_quiet = |&(min, size): &(IVec2, IVec2)| {
            let inside = |p: IVec2| p.cmpge(min).all() && p.cmplt(min + size).all();
            ![m.start, m.exit].into_iter().any(inside)
                && !m.in_hall(min + size / 2)
                && !self.actors.iter().any(|a| inside(a.pos))
                && !self.items.iter().any(|it| inside(it.pos))
                && !m.braziers.iter().any(|&b| inside(b))
                && !m.haunts.iter().any(|h| (h.0, h.1) == (min, size))
                && !m.decor.iter().enumerate().any(|(i, d)| d.def().opens.is_some() && inside(m.pos(i)))
        };
        rooms.into_iter().filter(is_quiet).collect()
    }

    /// A monster for the tile `p`: in a creature's haunt, more often than not
    /// one of its keepers.
    fn pick_monster_at(&mut self, p: IVec2) -> Kind {
        if let Some(haunt) = self.map.haunt(p) {
            let keeper = Kind::keeper(haunt);
            if keeper.stats().native_depth().is_some_and(|first| first <= self.depth) && self.rng.chance(HAUNT_PULL) {
                return keeper;
            }
        }
        self.pick_monster()
    }

    fn pick_monster(&mut self) -> Kind {
        let pool: Vec<Kind> = Kind::spawnable(self.depth).collect();
        let weight = |k: &Kind| k.stats().spawn.map_or(0, |s| s.weight);
        let total: i32 = pool.iter().map(weight).sum();
        let mut roll = self.rng.range(0, total);
        for k in &pool {
            roll -= weight(k);
            if roll < 0 {
                return *k;
            }
        }
        pool[0]
    }

    fn refresh_view(&mut self) {
        let pos = self.actors[0].pos;
        let radius = self.light_radius();
        fov::compute(&mut self.map, pos, radius);
        if pos != self.flow_origin {
            self.flow = self.map.distances(pos);
            self.flow_origin = pos;
        }
        for it in &self.items {
            if let ItemKind::Curio(id) = it.kind
                && self.map.is_visible(it.pos)
                && !self.curios_seen.contains(&id)
            {
                self.curios_seen.push(id);
                self.records.note_curio(id);
            }
        }
    }

    // ---------------------------------------------------------------- player

    fn update_player(&mut self, dt: f32, input: &Input) {
        let p = &mut self.actors[0];
        p.cooldown = (p.cooldown - dt).max(0.0);
        let (pos, ready) = (p.pos, p.cooldown <= 0.0);
        self.flare_ready = (self.flare_ready - dt).max(0.0);
        self.queasy = (self.queasy - dt).max(0.0);
        if let Some((sfx, pace)) = self.stride {
            self.footfall -= dt;
            // A footfall due partway through a step (a diagonal one) lands here;
            // one due as the step ends waits for the next step to begin.
            if !ready && self.footfall <= 0.0 {
                self.sound(sfx);
                self.footfall = pace;
            }
        }

        if self.in_well() {
            return;
        }
        if self.drinking > 0.0 {
            self.drinking = (self.drinking - dt).max(0.0);
            if self.drinking <= 0.0 {
                self.finish_drink();
            }
            return;
        }
        if let Some((at, left)) = self.kneeling {
            // Walking away abandons it; otherwise the lamplighter is tied up until it's done.
            if input.dir != IVec2::ZERO {
                self.kneeling = None;
            } else {
                if left > dt {
                    self.kneeling = Some((at, left - dt));
                } else {
                    self.kneeling = None;
                    self.finish_kneel(at);
                }
                return;
            }
        }
        self.update_offer();
        if let (Some(k), Some(_), false) = (input.pick, self.offer, self.pouch_has_room()) {
            self.swap_curio(k);
            self.update_offer();
        }
        if input.descend && self.offer.is_some() && self.pouch_has_room() {
            return self.take_offer();
        }
        if input.flare {
            self.flare();
        }
        if input.quaff {
            self.quaff();
        }
        if input.descend && !(ready && self.handle_clapper()) {
            match self.map.tile(pos) {
                Tile::Stairs if self.boss_alive() => {
                    self.sound(Sfx::Denied);
                    self.log(QUEST.boss.blocks, RED);
                }
                Tile::Stairs if self.barred() => self.strike_bars(),
                Tile::Stairs if self.flooded && self.depth == WELL_DEPTH => {
                    self.sound(Sfx::Denied);
                    self.log(lore::STAIR_FLOODED, SKYBLUE);
                }
                Tile::Stairs => {
                    self.leave_duty();
                    return self.descend();
                }
                Tile::StairsUp => return self.ascend(),
                Tile::Rope => return self.climb_rope(),
                Tile::BellRope => self.ring_bell(),
                Tile::TowerLadder => self.climb_tower(),
                Tile::Hatch => self.leave_belfry(),
                Tile::Well => return self.descend_well(),
                _ if self.map.chest_near(pos).is_some() => {
                    if let (true, Some(at)) = (ready, self.map.chest_near(pos)) {
                        self.open_chest(at);
                        return;
                    }
                }
                _ => match self
                    .niche_to_kneel_at(pos)
                    .or_else(|| self.wheel_near(pos))
                    .or_else(|| self.breach_near(pos))
                    .or_else(|| self.map.cold_brazier_near(pos))
                {
                    Some(at) if ready => {
                        self.kneeling = Some((at, KNEEL_TIME));
                        self.stride = None;
                    }
                    Some(_) => {}
                    None => self.log("There are no stairs here.", GRAY),
                },
            }
        }

        let dir = input.dir;
        if self.hold_after_talk && dir == IVec2::ZERO {
            self.hold_after_talk = false;
        }
        if ready && dir != IVec2::ZERO && !self.hold_after_talk {
            // Diagonals that are blocked slide along walls instead.
            // Sliding never strikes a cracked wall: only a blow straight on does.
            if !self.try_act(0, dir) && dir.x != 0 && dir.y != 0 && !self.try_act(0, ivec2(dir.x, 0)) {
                let along = ivec2(0, dir.y);
                if self.map.secret_at(self.actors[0].pos + along).is_none() {
                    self.try_act(0, along);
                }
            }
            let brim = "The old well stands full to the brim. The water tastes of iron.";
            if self.map.tile(self.actors[0].pos + dir) == Tile::WellFull
                && self.messages.last().is_none_or(|m| m.text != brim)
            {
                self.log(brim, GRAY);
            }
        }
        if self.actors[0].cooldown <= 0.0 {
            self.stride = None;
        }
    }

    /// How much of the flare's wait is left, from 1 just after it is raised down
    /// to 0 when it is ready again.
    pub fn flare_cooldown(&self) -> f32 {
        (self.flare_ready / self.flare_wait()).clamp(0.0, 1.0)
    }

    /// Raises the lamp in a burst of light. Everything next to the lamplighter is
    /// driven back a tile and staggered, and loses any blow it was winding up.
    /// The Warden gives no ground, and its chain cast is dazzled away but its
    /// cleave comes down regardless. The oil in the lamp, if any, adds its own
    /// effect. Returns how many foes it drove back or froze.
    fn flare(&mut self) -> usize {
        if self.depth == 0 {
            self.log("There is nothing here to drive off.", GRAY);
            return 0;
        }
        if self.hands_full() {
            self.sound(Sfx::Denied);
            self.log(lore::CLAPPER_HANDS_FULL, GRAY);
            return 0;
        }
        if self.flare_ready > 0.0 {
            self.sound(Sfx::Denied);
            self.log(format!("The lamp is still guttering ({:.0}s).", self.flare_ready.ceil()), GRAY);
            return 0;
        }
        self.flare_ready = self.flare_wait();
        self.flare_glow = FLARE_GLOW;
        let p = &mut self.actors[0];
        p.cooldown = p.cooldown.max(FLARE_RECOVERY);
        let (ppos, at) = (p.pos, p.draw);
        self.stride = None;
        self.sound(Sfx::Flare);
        self.shake = self.shake.max(0.2);
        let effect = self.oil.map(|id| id.oil().effect);
        self.burst(at, self.oil.map_or(GOLD, |id| id.oil().colour), 14);
        self.flare_heard();
        let mut driven = 0;
        for i in 1..self.actors.len() {
            if !self.actors[i].alive || self.actors[i].down > 0.0 {
                continue;
            }
            let (pos, chain) = (self.actors[i].pos, self.actors[i].kind.stats().traits.chain);
            let range = (pos - ppos).abs().max_element();
            // Neither the Warden, which gives no ground, nor an eel under the surface can be frozen.
            let frozen = match effect {
                Some(Effect::Freeze { reach, secs })
                    if range <= reach
                        && !self.actors[i].kind.holds_ground()
                        && !self.actors[i].beneath_notice()
                        && self.map.clear_line(ppos, pos) =>
                {
                    Some(secs)
                }
                _ => None,
            };
            if range <= 1 || frozen.is_some() {
                self.struck(i);
            }
            let a = &mut self.actors[i];
            if range <= 1 || frozen.is_some() {
                // Dazzled: whatever it was winding up is gone (all but a cleave).
                a.windup = 0.0;
                a.chain = 0.0;
                a.chain_path.clear();
                a.shock = 0.0;
                a.shock_area.clear();
                a.exposed = 0.0;
                a.alert = true;
                a.lost = 0.0;
                a.cooldown = a.cooldown.max(FLARE_STAGGER);
                if let Some(secs) = frozen {
                    a.cooldown = a.cooldown.max(secs);
                    a.oiled.frozen = secs;
                    let (at, frost) = (a.draw, OilId::Frost.oil().colour);
                    self.burst(at, frost, 8);
                    self.sound_at(Sfx::WallCrack, pos);
                } else {
                    self.knock_back(i, (pos - ppos).signum(), FLARE_STAGGER);
                }
                if let Some(Effect::Burn { secs, every, .. }) = effect {
                    let oiled = &mut self.actors[i].oiled;
                    (oiled.burning, oiled.next_burn) = (secs, every);
                }
                driven += 1;
            } else if a.chain > 0.0 && chain.is_some_and(|c| range <= c.reach) && self.map.clear_line(ppos, pos) {
                a.chain = 0.0;
                a.chain_path.clear();
                a.cooldown = a.cooldown.max(FLARE_STAGGER);
                let at = a.draw;
                self.float_text(at - vec2(0.0, 0.3), "dazzled", YELLOW);
            }
        }
        if driven > 0 && self.has_curio(CurioId::WickAsh) {
            let p = &mut self.actors[0];
            let heal = (ASH_HEAL * driven as i32).min(p.max_hp - p.hp);
            if heal > 0 {
                p.hp += heal;
                self.float_text(at, format!("+{heal}"), GREEN);
            }
        }
        match effect {
            Some(Effect::Arc { reach, leap, foes, stagger, damage }) => {
                self.arc(ppos, (reach, leap), foes, stagger, damage)
            }
            Some(Effect::Mark { reach, secs, .. }) => {
                for i in 1..self.actors.len() {
                    let a = &self.actors[i];
                    let near = (a.pos - ppos).abs().max_element() <= reach;
                    if a.alive && !a.beneath_notice() && near && self.map.clear_line(ppos, a.pos) {
                        self.actors[i].oiled.marked = secs;
                    }
                }
            }
            _ => {}
        }
        driven
    }

    /// How long the lamp takes to recover from a flare.
    fn flare_wait(&self) -> f32 {
        if self.has_curio(CurioId::CrackedLens) { FLARE_COOLDOWN * LENS_FLARE } else { FLARE_COOLDOWN }
    }

    /// Lightning from `from` to the nearest foe within `reach`, and on from foe to foe within
    /// `leap`, striking each once and `foes` at most.
    fn arc(&mut self, from: IVec2, (reach, leap): (i32, i32), foes: usize, stagger: f32, damage: Might) {
        let colour = OilId::Storm.oil().colour;
        let (mut at, mut reach, mut struck) = (from, reach, Vec::new());
        while struck.len() < foes {
            let next = (1..self.actors.len())
                .filter(|i| !struck.contains(i))
                .filter(|&i| {
                    let a = &self.actors[i];
                    a.alive
                        && !a.beneath_notice()
                        && (a.pos - at).abs().max_element() <= reach
                        && self.map.clear_line(at, a.pos)
                })
                .min_by_key(|&i| (self.actors[i].pos - at).length_squared());
            let Some(i) = next else { break };
            let to = self.actors[i].pos;
            // A ragged line of sparks along the bolt.
            let (a, b) = (at.as_vec2() + 0.5, to.as_vec2() + 0.5);
            let sparks = ((b - a).length() * BOLT_SPARKS) as i32;
            for k in 0..=sparks {
                let stray = vec2(self.fx.f32() - 0.5, self.fx.f32() - 0.5) * 0.3;
                let p = a.lerp(b, k as f32 / sparks.max(1) as f32) + stray;
                self.particles.push(Particle { size: 2.0, ..Particle::dot(p, Vec2::ZERO, colour, 0.25) });
            }
            self.oil_blow(i, damage.at(self.depth), colour);
            let foe = &mut self.actors[i];
            foe.cooldown = foe.cooldown.max(stagger);
            struck.push(i);
            (at, reach) = (to, leap);
        }
        if !struck.is_empty() {
            self.sound(Sfx::EelShock);
        }
    }

    /// Monster `i` is hurt by the lamp's oil, which no hide keeps out.
    fn oil_blow(&mut self, i: usize, dmg: i32, colour: Color) {
        self.begin_closet_fight(i);
        let a = &mut self.actors[i];
        a.hp -= dmg;
        a.flash = FLASH_RED;
        a.alert = true;
        a.lost = 0.0;
        let (at, hp) = (a.draw, a.hp);
        self.float_text(at, dmg.to_string(), colour);
        self.burst(at, colour, 5);
        self.struck(i);
        if hp <= 0 {
            self.kill(i);
        }
    }

    /// Runs down what the lamp's oil has done to each monster: fire hurts as it burns.
    fn update_oiled(&mut self, dt: f32) {
        for i in 1..self.actors.len() {
            let a = &mut self.actors[i];
            let wet = self.map.tile(a.pos) == Tile::Water;
            let o = &mut a.oiled;
            o.frozen = (o.frozen - dt).max(0.0);
            o.marked = (o.marked - dt).max(0.0);
            if !a.alive || o.burning <= 0.0 {
                continue;
            }
            o.burning = if wet { 0.0 } else { o.burning - dt };
            o.next_burn -= dt;
            if wet || o.next_burn > 0.0 {
                continue;
            }
            let ember = OilId::Ember.oil();
            if let Effect::Burn { every, damage, .. } = ember.effect {
                o.next_burn += every;
                self.oil_blow(i, damage.at(self.depth), ember.colour);
            }
        }
    }

    /// A monster slain with the grave oil's mark on it bursts, hurting the other monsters beside it.
    fn grave_burst(&mut self, pos: IVec2) {
        let grave = OilId::Grave.oil();
        let Effect::Mark { damage, .. } = grave.effect else { return };
        for k in 0..GRAVE_SPARKS {
            let angle = k as f32 / GRAVE_SPARKS as f32 * std::f32::consts::TAU;
            let vel = vec2(angle.cos(), angle.sin()) * 6.0;
            self.particles.push(Particle::dot(pos.as_vec2() + 0.5, vel, grave.colour, 0.45));
        }
        self.sound_at(Sfx::EggBreak, pos);
        self.shake = self.shake.max(0.15);
        for i in 1..self.actors.len() {
            let a = &self.actors[i];
            if a.alive && !a.beneath_notice() && (a.pos - pos).abs().max_element() <= 1 {
                self.oil_blow(i, damage.at(self.depth), grave.colour);
            }
        }
    }

    /// Throws open the chest at `at`. What it holds is rolled from the level and the spot alone,
    /// so a daily descent's chests hold the same for everyone.
    fn open_chest(&mut self, at: IVec2) {
        let Some(opened) = self.map.decor(at).def().opens else { return };
        self.map.set_decor(at, opened);
        self.stride = None;
        self.actors[0].cooldown = CHEST_TIME;
        self.sound(Sfx::ChestOpen);
        self.burst(at.as_vec2(), GOLD, 12);
        let spot = ((self.depth as u64) << 32) + self.map.idx(at) as u64;
        let mut rng = Rng::new(self.town_seed ^ spot.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xC4E5);
        let mut roll = rng.range(0, CHEST_FINDS.iter().map(|f| f.1).sum());
        let mut find = Find::Gold;
        for (f, weight) in CHEST_FINDS {
            if roll < weight {
                find = f;
                break;
            }
            roll -= weight;
        }
        // Gold either way, if less of it beside a rarer find; and in full once no curio is left to find.
        let gold = rng.range(CHEST_GOLD.0, CHEST_GOLD.1 + 1) + self.depth * CHEST_GOLD_PER_DEPTH;
        let rare = match find {
            Find::Gold => None,
            Find::Curio => self.roll_curio(&mut rng).map(ItemKind::Curio),
            Find::Oil => {
                let k = rng.range(0, oil::ALL.len() as i32) as usize;
                // Never the one already burning: the next along instead.
                let k = if self.oil == Some(oil::ALL[k].id) { (k + 1) % oil::ALL.len() } else { k };
                Some(ItemKind::Oil(oil::ALL[k].id))
            }
        };
        let gold = if rare.is_some() { gold / 3 } else { gold };
        self.gold += gold;
        self.sound(Sfx::Coin);
        self.float_text(at.as_vec2(), format!("+{gold}g"), GOLD);
        self.log(format!("You open the chest: {gold} gold."), GOLD);
        let me = self.actors[0].pos;
        match rare {
            // Into the lamp at once if it burns plain. Otherwise it's the lamplighter's choice, so it is
            // set down a step away: walking onto it swaps the two.
            Some(ItemKind::Oil(id)) if self.oil.is_none() => self.pour_oil(id),
            Some(ItemKind::Oil(id)) => {
                let free = |p: &IVec2| {
                    self.map.can_step(me, *p - me)
                        && self.map.tile(*p) == Tile::Floor
                        && !self.items.iter().any(|it| it.pos == *p)
                };
                let pos = DIRS8.into_iter().map(|d| me + d).find(free).unwrap_or(me);
                self.items.push(Item { kind: ItemKind::Oil(id), pos });
                let o = id.oil();
                self.log(format!("{}: {} Step on it to swap.", o.name, o.blurb), o.colour);
            }
            Some(kind) => {
                self.items.push(Item { kind, pos: me });
                self.gather();
            }
            None => {}
        }
    }

    /// Pours an oil into the lamp, and returns the one it replaces.
    fn swap_oil(&mut self, id: OilId) -> Option<OilId> {
        let o = id.oil();
        self.sound(Sfx::Curio);
        self.float_text(self.actors[0].draw, o.name, o.colour);
        self.log(format!("You fill the lamp with {}. {}", o.name.to_lowercase(), o.blurb), o.colour);
        self.oil.replace(id)
    }

    /// Pours a newly found oil into a lamp that burned plain, with a banner to mark it.
    pub fn pour_oil(&mut self, id: OilId) {
        self.swap_oil(id);
        self.banner = Some(Banner { lines: id.oil().banner, icon: Some(id.oil().sprite), at: self.time });
    }

    /// Goes down to the first level with a chest and stands beside it (for `--chest`).
    pub fn peek_at_chest(&mut self) {
        while self.depth < 12 {
            let chest = (0..self.map.decor.len()).find(|&i| self.map.decor[i].def().opens.is_some());
            if let Some(i) = chest {
                return self.stand_beside(self.map.pos(i));
            }
            self.descend();
        }
    }

    /// Stands a step or two from this level's stair down (for `--stair`).
    pub fn peek_at_stair(&mut self) {
        self.stand_beside(self.map.exit);
        // Before its first step, where nothing of the flight is hidden.
        if let Some(d) = self.map.stair_way().filter(|&d| self.map.open(self.map.exit - d)) {
            let foot = self.map.exit - d;
            let player = &mut self.actors[0];
            player.pos = foot;
            player.draw = foot.as_vec2();
            self.camera = foot.as_vec2();
            self.refresh_view();
        }
    }

    /// Starts drinking a potion. It heals once it's down, `DRINK_TIME` later.
    fn quaff(&mut self) {
        let p = &self.actors[0];
        if self.potions == 0 {
            self.log("You have no potions.", GRAY);
        } else if p.hp >= p.max_hp {
            self.log("You are already at full health.", GRAY);
        } else if self.queasy > 0.0 {
            self.sound(Sfx::Denied);
            self.log("Your stomach hasn't settled from the last potion.", GRAY);
        } else {
            self.potions -= 1;
            self.potions_drunk += 1;
            self.drinking = self.drink_time();
            self.stride = None;
            self.sound(Sfx::Drink);
            if self.depth > 0
                && self.bounty.is_some_and(|b| matches!(b.task, Task::NoDrink { .. }) && b.stage == Stage::Taken)
            {
                self.bounty = None;
                self.log("You drink, and Captain Hask's bounty is forfeit.", RED);
            }
        }
    }

    /// How long a potion takes to drink: half as long with the well-bucket.
    fn drink_time(&self) -> f32 {
        if self.has_curio(CurioId::WellBucket) { DRINK_TIME / 2.0 } else { DRINK_TIME }
    }

    fn finish_drink(&mut self) {
        let p = &self.actors[0];
        let mut heal = (p.max_hp * 2 / 5).max(8);
        heal = heal.min(POTION_HEAL_CAP);
        if self.has_curio(CurioId::WellBucket) {
            heal = heal * BUCKET_HEAL.0 / BUCKET_HEAL.1;
        }
        if self.has_curio(CurioId::GraveTallow) {
            heal = heal * TALLOW_POTION.0 / TALLOW_POTION.1;
        }
        let heal = heal.min(p.max_hp - p.hp);
        let at = p.draw;
        self.actors[0].hp += heal;
        self.queasy = QUEASY_TIME;
        self.float_text(at, format!("+{heal}"), GREEN);
        self.burst(at, Color::from_rgba(214, 56, 56, 255), 10);
        self.log(format!("You drink a potion and recover {heal} HP."), GREEN);
    }

    /// How far through drinking a potion the player is, from 0 to 1, or None if not drinking.
    pub fn drink_progress(&self) -> Option<f32> {
        (self.drinking > 0.0 && !self.dead).then(|| 1.0 - self.drinking / self.drink_time())
    }

    /// How far through kneeling to light a brazier the player is, from 0 to 1, or None if not kneeling.
    pub fn kneel_progress(&self) -> Option<f32> {
        self.kneeling.filter(|_| !self.dead).map(|(_, left)| 1.0 - left / KNEEL_TIME)
    }

    /// The brazier or niche the player is kneeling at, while they are.
    pub fn kneeling_at(&self) -> Option<IVec2> {
        self.kneeling.map(|(at, _)| at)
    }

    /// A blow breaks the lamplighter's kneel, with what they knelt for undone.
    fn break_kneel(&mut self) {
        if let Some((at, _)) = self.kneeling.take() {
            let cold = self.map.decor(at) == map::Decor::BrazierCold;
            let undone = if cold { "The brazier stays cold." } else { "The prayer goes unsaid." };
            self.log(format!("The blow breaks your kneel. {undone}"), ORANGE);
        }
    }

    /// The kneel is done: the brazier at `at` takes the lamp's flame and stays lit.
    /// Lighting the last of a level's braziers shows the stair down on the map
    /// and steadies the lamplighter with a little health.
    fn light_brazier(&mut self, at: IVec2) {
        self.map.set_decor(at, map::Decor::BrazierLit);
        self.sound(Sfx::BrazierLight);
        let draw = at.as_vec2();
        for k in 0..BRAZIER_SPARKS {
            let angle = k as f32 / BRAZIER_SPARKS as f32 * std::f32::consts::TAU;
            let vel = vec2(angle.cos(), angle.sin() * 0.5) * 2.0 - vec2(0.0, 2.2);
            self.particles.push(Particle::dot(draw + vec2(0.5, 0.4), vel, ORANGE, 0.7));
        }
        let (lit, all) = self.map.braziers_lit();
        if lit < all {
            self.log(format!("The brazier catches. {lit} of {all} lit on this level."), ORANGE);
            self.show_next_brazier(at);
            return;
        }
        self.hearsay.trip.lit += 1;
        // The last one: a reward for the whole round.
        let heal = self.show_the_way();
        self.log(
            format!("The last brazier catches. Every flame here burns, and the way down shows itself (+{heal} HP)."),
            GOLD,
        );
        self.shake = self.shake.max(0.1);
        if self.duty_undone().is_some_and(|c| matches!(c.duty.def().task, duties::Task::Braziers | duties::Task::Dusk))
        {
            self.finish_duty();
        }
    }

    fn on_player_moved(&mut self) {
        self.scorch_if_flaring(0);
        self.gather();
        self.note_tile();
    }

    /// Picks up what lies underfoot.
    fn gather(&mut self) {
        let pos = self.actors[0].pos;
        let mut i = 0;
        while i < self.items.len() {
            if self.items[i].pos != pos {
                i += 1;
                continue;
            }
            // Some curios stay where they lie, to choose over (`offer`): any with a full pouch,
            // a cursed one, and one put down on purpose. So does one already carried (a daily
            // descent can lay a second).
            if let ItemKind::Curio(id) = self.items[i].kind {
                let c = id.curio();
                let why = if self.has_curio(id) {
                    Some("You already carry one.")
                } else if !self.pouch_has_room() {
                    Some("Your pouch is full.")
                } else if id.cursed() {
                    Some("It is cursed: once taken, it can't be put down.")
                } else if self.curios_laid.contains(&id) {
                    Some("You put it down here.")
                } else {
                    None
                };
                if let Some(why) = why {
                    self.log(format!("You find {}: {} {why}", c.name, c.blurb), PURPLE);
                    i += 1;
                    continue;
                }
            }
            if self.items[i].kind == ItemKind::Potion && self.potions >= self.potion_cap() {
                // It stays where it lies; come back for it once there's room.
                self.log(format!("You can't carry more than {} potions.", self.potion_cap()), GRAY);
                i += 1;
                continue;
            }
            match self.items.swap_remove(i).kind {
                ItemKind::Potion => {
                    self.potions += 1;
                    self.sound(Sfx::PotionPickup);
                    self.log("You pick up a healing potion. [Q] to drink.", SKYBLUE);
                }
                ItemKind::Gold(n) => {
                    self.gold += n;
                    self.sound(Sfx::Coin);
                    self.float_text(pos.as_vec2(), format!("+{n}g"), GOLD);
                }
                ItemKind::Curio(id) => self.take_curio(id),
                ItemKind::Oil(id) => {
                    if let Some(old) = self.swap_oil(id) {
                        // At the front, where this pass has already been.
                        self.items.insert(0, Item { kind: ItemKind::Oil(old), pos });
                        i += 1;
                    }
                }
                // Lifted with both hands, on purpose (see `handle_clapper`).
                ItemKind::Relic => {}
                ItemKind::Page => self.take_page(),
                ItemKind::Key => self.take_key(),
            }
        }
    }

    /// Says what the tile underfoot is for, if it is a way somewhere.
    fn note_tile(&mut self) {
        match self.map.tile(self.actors[0].pos) {
            Tile::Stairs if self.depth == 0 => {
                self.log("The abbey stair leads to the top of the Underkeep. Press [Space] to descend.", GOLD)
            }
            Tile::Stairs if self.barred() => self.log(lore::DUTY_BARRED, GOLD),
            Tile::Stairs if self.flooded && self.depth == WELL_DEPTH => self.log(lore::STAIR_FLOODED, SKYBLUE),
            Tile::Stairs => self.log("Stairs lead down. Press [Space] to descend.", GOLD),
            Tile::StairsUp if self.depth == 1 => {
                self.log("A ladder climbs back up to Hollowmere. Press [Space] to climb.", GOLD)
            }
            Tile::StairsUp => {
                let above = self.depth - 1;
                self.log(format!("A ladder climbs to depth {above}. Press [Space] to climb."), GOLD)
            }
            Tile::Rope => self.log("A rope climbs straight up to Hollowmere. Press [Space] to climb.", GOLD),
            Tile::BellRope if self.has(QUEST.finale.reached) => {
                self.log("The great bell hangs quiet above you, its voice returned.", GOLD)
            }
            Tile::BellRope if self.has(QUEST.relic.found) => {
                self.log("The great bell's rope. Press [Space] to hang the clapper and ring it.", GOLD)
            }
            Tile::BellRope => self.log("The great bell of Hollowmere hangs silent above you. It has no clapper.", GRAY),
            Tile::TowerLadder => self.log("A ladder climbs to the belfry. Press [Space] to climb.", GOLD),
            Tile::Hatch => self.log("The trapdoor leads back down the tower. Press [Space] to climb down.", GOLD),
            Tile::Well => {
                let depth = self.deepest.max(1);
                self.log(format!("A rope hangs down the old well to depth {depth}. Press [Space] to climb down."), GOLD)
            }
            _ => {}
        }
    }

    // ---------------------------------------------------------------- town

    /// Pulls the great bell's rope. With the clapper, the bell rings for the
    /// first time since the winter it fell silent: the run's ending beat.
    fn ring_bell(&mut self) {
        if self.has(QUEST.finale.reached) {
            self.log("The bell has spoken. Brother Edric will ring it at dusk now.", GRAY);
        } else if !self.has(QUEST.relic.found) {
            self.sound(Sfx::Denied);
            self.log("The rope moves, but the bell has no clapper. It makes no sound.", GRAY);
        } else {
            self.reach(QUEST.finale.reached);
            self.flooded = false;
            if self.armor <= self.class().start.armor {
                self.events.push(Event::Feat(Feat::PlainCloth));
            }
            self.bell_rung_at = Some(self.time);
            self.hearsay.note(Fact::BellRung, "");
            self.sound(Sfx::Bell);
            self.shake = 0.6;
            self.actors[0].cooldown = 1.5;
            self.log("You hang the clapper and pull. The great bell rings out over Hollowmere.", GOLD);
            self.log(lore::BELFRY_LIGHT, SKYBLUE);
        }
    }

    /// Climbs the ladder at the foot of the bell tower into the belfry, which
    /// stands in for the town map until the player climbs back down.
    pub fn climb_tower(&mut self) {
        let belfry = map::belfry();
        let at = belfry.start;
        let sign = Sign::place(&belfry, at, lore::BELFRY_SIGN.iter().map(|l| l.to_string()).collect());
        let town = std::mem::replace(&mut self.map, belfry);
        self.ground_floor = Some(GroundFloor {
            map: town,
            npcs: std::mem::take(&mut self.npcs),
            walkers: std::mem::take(&mut self.walkers),
            sign: std::mem::replace(&mut self.sign, sign),
            level_start: std::mem::replace(&mut self.level_start, self.time),
        });
        self.arrive(at);
        self.checkpoint = true;
        self.sound(Sfx::Stairs);
        self.log("You climb up into the belfry, where the great bell hangs from its beam.", GOLD);
    }

    /// Climbs back down from the belfry to the foot of the bell tower.
    pub fn leave_belfry(&mut self) {
        let Some(below) = self.ground_floor.take() else { return };
        self.map = below.map;
        self.npcs = below.npcs;
        self.walkers = below.walkers;
        self.sign = below.sign;
        self.level_start = below.level_start;
        self.arrive(self.map.tower);
        self.checkpoint = true;
        self.sound(Sfx::Stairs);
        self.log("You climb back down the tower.", GOLD);
    }

    /// Whether the player is up in the belfry.
    pub fn in_belfry(&self) -> bool {
        self.ground_floor.is_some()
    }

    /// While the player is up in the belfry, the town below and its people,
    /// for the view down from the tower.
    pub fn town_below(&self) -> Option<(&Map, &[Npc], &[Walker])> {
        self.ground_floor.as_ref().map(|b| (&b.map, &b.npcs[..], &b.walkers[..]))
    }

    /// Runs `f` with the town below swapped back in and the player standing at
    /// the foot of the tower, as if they had never climbed it.
    fn with_town_below(&mut self, f: impl FnOnce(&mut Self)) {
        let Some(mut below) = self.ground_floor.take() else { return };
        std::mem::swap(&mut self.map, &mut below.map);
        std::mem::swap(&mut self.npcs, &mut below.npcs);
        std::mem::swap(&mut self.walkers, &mut below.walkers);
        let up = std::mem::replace(&mut self.actors[0].pos, self.map.tower);
        f(self);
        self.actors[0].pos = up;
        std::mem::swap(&mut self.map, &mut below.map);
        std::mem::swap(&mut self.npcs, &mut below.npcs);
        std::mem::swap(&mut self.walkers, &mut below.walkers);
        self.ground_floor = Some(below);
    }

    /// Puts the player at `at` on the current map, as on arriving there. Also
    /// the `--at` dev flag.
    pub fn arrive(&mut self, at: IVec2) {
        let p = &mut self.actors[0];
        p.pos = at;
        p.draw = at.as_vec2();
        p.bump = Vec2::ZERO;
        self.camera = at.as_vec2();
        self.stride = None;
        self.surfacing = None;
        self.texts.clear();
        self.particles.clear();
        self.ghosts.clear();
        self.flow_origin = ivec2(-1, -1);
        self.refresh_view();
    }

    fn npc_at(&self, p: IVec2) -> Option<usize> {
        self.npcs.iter().position(|n| n.pos == p)
    }

    fn walker_at(&self, p: IVec2) -> Option<usize> {
        self.walkers.iter().position(|w| w.pos == p)
    }

    /// Whether a townsperson or passer-by may step onto `to`: open ground,
    /// clear of everyone, and not a stair, rope, well or water.
    fn folk_can_enter(&self, from: IVec2, d: IVec2) -> bool {
        let to = from + d;
        self.map.can_step(from, d)
            && !matches!(
                self.map.tile(to),
                Tile::Stairs | Tile::Water | Tile::BellRope | Tile::Well | Tile::TowerLadder | Tile::Hatch
            )
            && self.occupant(to).is_none()
            && self.npc_at(to).is_none()
            && self.walker_at(to).is_none()
    }

    /// Townsfolk with something to say keep to their spot, shuffling a step
    /// now and then. While the player is near they hold still and turn to face
    /// them, so nobody has to be chased down for a word.
    fn update_npcs(&mut self, dt: f32) {
        self.update_calls(dt);
        let player = self.actors[0].pos;
        for i in 0..self.npcs.len() {
            let (pos, home) = (self.npcs[i].pos, self.npcs[i].home);
            // Whoever is speaking stands still for it, and looks where the gesture has them look.
            if let Some(said) = &self.npcs[i].speech {
                if player.x != pos.x {
                    self.npcs[i].flip = (player.x < pos.x) != (said.gesture == Gesture::TurnAway);
                }
                continue;
            }
            if (player - pos).abs().max_element() <= TALK_RANGE {
                if player.x != pos.x {
                    self.npcs[i].flip = player.x < pos.x;
                }
                continue;
            }
            self.npcs[i].timer -= dt;
            let wander = self.npcs[i].person().wander;
            if self.npcs[i].timer > 0.0 {
                continue;
            }
            self.npcs[i].timer = 2.0 + self.folk_rng.f32() * 3.0;
            // Anyone nudged off their spot heads back to it first.
            let d = if pos != home {
                (home - pos).signum()
            } else if wander > 0 {
                DIRS8[self.folk_rng.range(0, 8) as usize]
            } else {
                continue;
            };
            let to = pos + d;
            if (to - home).abs().max_element() <= wander.max(1) && self.folk_can_enter(pos, d) {
                self.npcs[i].pos = to;
                if d.x != 0 {
                    self.npcs[i].flip = d.x < 0;
                }
            }
        }
    }

    /// The run's totals, for telling one trip from another.
    fn tally(&self) -> Tally {
        Tally {
            time: self.time,
            kills: self.kills,
            hits: self.hits_taken,
            drunk: self.potions_drunk,
            deepest: self.deepest,
            boss_fell: self.has(Milestone::WardenLaidToRest),
        }
    }

    /// Whether the boss is on this level, alive and after the lamplighter.
    fn boss_roused(&self) -> bool {
        self.actors.iter().any(|a| a.alive && a.alert && a.kind == QUEST.boss.monster)
    }

    /// Home again: the town takes the lamplighter's measure.
    fn weigh_trip(&mut self) {
        // A find put down again below is no news.
        let carried = |key: &String| self.curios.iter().any(|c| c.key() == *key);
        self.hearsay.trip.found = self.hearsay.trip.found.take().filter(carried);
        let p = &self.actors[0];
        let home = Return { now: self.tally(), hp: p.hp, max_hp: p.max_hp, gold: self.gold, potions: self.potions };
        self.hearsay.come_home(&home);
        self.call_gap = 1.0;
    }

    /// Dice for the town's talk, apart from every other die: who says what never
    /// touches the dungeon, the bounties or a daily descent.
    fn talk_rng(&self) -> Rng {
        Rng::new(self.town_seed ^ 0x7E11 ^ (u64::from(self.town_visits) << 20) ^ u64::from(self.hearsay.called))
    }

    /// Villagers in sight call out about the last trip as the lamplighter goes by, one
    /// at a time and never holding anyone up. Up in the belfry nobody does.
    fn update_calls(&mut self, dt: f32) {
        for n in &mut self.npcs {
            n.speech = n.speech.take().map(|s| Speech { age: s.age + dt, ..s }).filter(|s| s.age < SPEECH_SECS);
        }
        self.call_gap = (self.call_gap - dt).max(0.0);
        if self.call_gap > 0.0 || self.hearsay.called >= MAX_CALLS || self.depth != 0 || self.ground_floor.is_some() {
            return;
        }
        let player = self.actors[0].pos;
        let near = |n: &Npc| (n.pos - player).abs().max_element();
        let Some(i) = (0..self.npcs.len())
            .filter(|&i| {
                let n = &self.npcs[i];
                near(n) <= CALL_RANGE && self.map.is_visible(n.pos) && self.hearsay.has_word(n.person().id)
            })
            .min_by_key(|&i| near(&self.npcs[i]))
        else {
            return;
        };
        let mut rng = self.talk_rng();
        let person = self.npcs[i].person();
        let Some((text, gesture)) = self.hearsay.deal(person.id, &mut rng) else { return };
        self.hearsay.called += 1;
        self.call_gap = CALL_GAP;
        self.log(format!("{}: \"{text}\"", person.name), LIGHTGRAY);
        self.npcs[i].speech = Some(Speech { text, gesture, age: 0.0 });
        self.sound_at(Sfx::Talk, self.npcs[i].pos);
    }

    /// Stands the lamplighter near a villager with the town talking of `deeds` (`Fact`
    /// ids, comma separated, with what it is about after a colon: `slew:goblin`). For the `--deeds` dev
    /// flag; errs on one it doesn't know.
    pub fn stage_deeds(&mut self, deeds: &str) -> Result<(), String> {
        let facts = deeds
            .split(',')
            .map(|deed| {
                let (id, about) = deed.split_once(':').map_or((deed, None), |(id, of)| (id, Some(of.to_owned())));
                Fact::from_id(id).map(|f| (f, about)).ok_or_else(|| format!("--deeds: no deed called \"{id}\""))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let deepest = self.deepest;
        while self.depth > 0 {
            self.climb_rope();
        }
        // They speak as to someone who has been below and come back.
        self.town_visits = self.town_visits.max(2);
        self.hearsay.stage(facts, deepest);
        self.call_gap = 0.0;
        Ok(())
    }

    /// Passers-by walk from errand to errand, pausing at each; sheep amble
    /// about their pasture.
    fn update_walkers(&mut self, dt: f32) {
        for i in 0..self.walkers.len() {
            let w = &mut self.walkers[i];
            w.hush = (w.hush - dt).max(0.0);
            w.timer -= dt;
            if w.timer > 0.0 {
                continue;
            }
            let kind = w.kind();
            w.timer = kind.pace * (0.8 + self.folk_rng.f32() * 0.4);
            let pos = w.pos;
            let step = if kind.grazes {
                // Mostly grazing in place; now and then a step to fresh grass.
                if self.folk_rng.chance(0.6) {
                    continue;
                }
                let d = DIRS8[self.folk_rng.range(0, 8) as usize];
                let mid = self.map.pasture;
                // One shoved out of the pasture (the player swaps places with it) heads back towards it.
                let out = |p: IVec2| ((p - mid).abs() - PASTURE).max(IVec2::ZERO).element_sum();
                let home = out(pos + d) == 0 || out(pos + d) < out(pos);
                (home && self.map.tile(pos + d) == Tile::Grass).then_some(d)
            } else if pos == w.goal {
                // Arrived: linger a while, then set off on another errand.
                let errands = &self.map.errands;
                let next = errands[self.folk_rng.range(0, errands.len() as i32) as usize];
                let w = &mut self.walkers[i];
                w.goal = next;
                w.timer = 2.0 + self.folk_rng.f32() * 4.0;
                continue;
            } else {
                let dist = self.map.distances(w.goal);
                let here = dist[self.map.idx(pos)];
                DIRS8
                    .iter()
                    .copied()
                    .filter(|&d| self.map.can_step(pos, d))
                    .map(|d| (dist[self.map.idx(pos + d)], d))
                    .filter(|&(to, _)| to < here)
                    .min_by_key(|&(to, d)| (to, d.x.abs() + d.y.abs()))
                    .map(|(_, d)| d)
            };
            let Some(d) = step else { continue };
            if self.folk_can_enter(pos, d) {
                let w = &mut self.walkers[i];
                w.pos = pos + d;
                w.blocked = 0;
                if d.x != 0 {
                    w.flip = d.x < 0;
                }
                // Diagonal steps take longer, as the player's do.
                w.timer *= d.as_vec2().length();
            } else {
                // Someone's in the way: wait, and after a few tries give up on
                // this errand and pick another.
                let w = &mut self.walkers[i];
                w.blocked += 1;
                if w.blocked > 4 {
                    w.blocked = 0;
                    w.goal = pos;
                }
            }
        }
    }

    pub fn progress(&self) -> Progress<'_> {
        Progress { visits: self.town_visits, deepest: self.deepest, milestones: &self.milestones }
    }

    /// Opens a conversation with townsperson `who` (an index into
    /// `townsfolk::ALL`), or straight into their shop. For the `--talk` dev flag.
    pub fn open_talk(&mut self, who: usize, shop: bool) {
        if let Some(n) = self.npcs.iter().position(|n| n.who == who) {
            self.talk_to(n);
            if shop {
                self.talk_choose(0);
            }
        }
    }

    /// Opens the window for giving to Hollowmere's restoration, by way of whoever keeps
    /// the fund. For the `--fund` dev flag.
    pub fn open_fund(&mut self) {
        let Some(keeper) = townsfolk::ALL.iter().position(|p| p.keeps_fund) else { return };
        self.open_talk(keeper, false);
        if let Some(at) = self.talk.as_ref().and_then(|t| t.choices().iter().position(|c| c.goto == Goto::Fund)) {
            self.talk_choose(at);
        }
    }

    fn talk_to(&mut self, n: usize) {
        let who = self.npcs[n].who;
        let person = &townsfolk::ALL[who];
        let topic = person.topic_for(&self.progress());
        let greeting = self.rng.range(0, person.topics[topic].greetings.len() as i32) as usize;
        // Turn to face the player.
        self.npcs[n].flip = self.actors[0].pos.x < self.npcs[n].pos.x;
        self.npcs[n].speech = None;
        // News of the last trip comes before the usual greeting. When the Warden has just
        // fallen or the bell rung, the greeting is already about that, so it stands alone.
        let story = [Fact::WardenFell, Fact::BellRung].iter().any(|f| self.hearsay.facts().contains(f));
        let mut rng = self.talk_rng();
        let news = if story { None } else { self.hearsay.deal(person.id, &mut rng).map(|(text, _)| text) };
        self.talk = Some(Talk {
            who,
            topic,
            greeting,
            news,
            node: None,
            shopping: false,
            funding: false,
            remark: None,
            restored: self.fund.restored_count(),
            selected: 0,
            notice: None,
            bounty: None,
        });
        self.sound(Sfx::Talk);
    }

    /// Picks reply `index` in the open conversation; out of range ends it.
    pub fn talk_choose(&mut self, index: usize) {
        let Some(talk) = &mut self.talk else { return };
        match talk.choices().get(index).map_or(Goto::End, |c| c.goto) {
            Goto::Node(n) => {
                talk.node = Some(n);
                talk.selected = 0;
                self.sound(Sfx::Talk);
            }
            Goto::Shop => {
                talk.shopping = true;
                talk.selected = 0;
                talk.notice = None;
                self.sound(Sfx::MenuConfirm);
            }
            Goto::Bounty => {
                let said = self.bounty_talk();
                self.say_bounty(said);
            }
            Goto::Accept => self.accept_bounty(),
            Goto::Collect => self.collect_bounty(),
            Goto::Fund => {
                talk.funding = true;
                talk.selected = 0;
                talk.notice = None;
                self.sound(Sfx::MenuConfirm);
            }
            Goto::Remark => {
                // Any restoration they haven't just spoken of.
                let done: Vec<Restoration> = restore::ALL
                    .iter()
                    .map(|i| i.which)
                    .filter(|&r| self.fund.restored(r) && talk.remark != Some(r))
                    .collect();
                if !done.is_empty() {
                    talk.remark = Some(done[self.folk_rng.range(0, done.len() as i32) as usize]);
                    talk.selected = 0;
                    self.sound(Sfx::Talk);
                }
            }
            Goto::End => self.end_talk(),
        }
    }

    // --------------------------------------------------------------- bounties

    /// Puts Hask's words about his bounty into the open conversation.
    fn say_bounty(&mut self, said: bounty::Talk) {
        if let Some(talk) = &mut self.talk {
            talk.bounty = Some(said);
            talk.selected = 0;
            self.sound(Sfx::Talk);
        }
    }

    /// What Hask says about his bounty, posting one first if he has none.
    fn bounty_talk(&mut self) -> bounty::Talk {
        if self.bounty.is_none() {
            self.bounty = self.roll_bounty();
        }
        self.bounty.as_ref().map_or_else(bounty::nothing_to_post, bounty::talk)
    }

    /// Whether anything of closet `closet` on `depth` is still alive.
    fn closet_stirs(&self, depth: i32, closet: u8) -> bool {
        let monsters = if depth == self.depth {
            Some(&self.actors[1..])
        } else {
            self.levels.get(&depth).map(|l| &l.monsters[..])
        };
        monsters.is_some_and(|ms| ms.iter().any(|a| a.alive && a.closet == Some(closet as usize)))
    }

    /// Picks a task from what the lamplighter has seen: a closet left with its pack
    /// still in it, or cold braziers, on the deepest level reached, or a trip without
    /// potions if there is one to be tempted by. Nothing sends the lamplighter back
    /// up to a floor shallower than the deepest one reached: no backfills.
    fn roll_bounty(&mut self) -> Option<Bounty> {
        let deepest = self.deepest;
        let mut closets: Vec<Task> = self
            .levels
            .iter()
            .filter(|&(&depth, _)| depth >= deepest)
            .flat_map(|(&depth, level)| (0..level.map.closets.len() as u8).map(move |closet| (depth, closet)))
            .filter(|&(depth, closet)| self.closet_stirs(depth, closet))
            .map(|(depth, closet)| Task::ClearCloset { depth, closet })
            .collect();
        // A trip goes one floor below the deepest reached. Only the Warden's stair stops that, so it is capped
        // at the boss's floor until the boss has fallen (anyone below it has already got past).
        let drowned = if self.flooded { WELL_DEPTH } else { i32::MAX };
        let trip = (deepest + 1).max(2).min(QUEST.boss.depth.max(deepest + 1)).min(drowned);
        // Braziers left cold on the deepest level reached.
        closets.extend(self.levels.iter().filter(|&(&depth, _)| depth >= deepest).filter_map(|(&depth, level)| {
            let (lit, all) = level.map.braziers_lit();
            // Not where it is the floor's own duty, which pays for itself.
            let duty = level.map.charge.as_ref().is_some_and(|c| c.duty.def().task == duties::Task::Braziers);
            (lit < all && !duty).then_some(Task::LightBraziers { depth })
        }));
        let dry = (self.potions > 0).then_some(Task::NoDrink { depth: trip });
        let task = match (closets.is_empty(), dry) {
            (true, dry) => dry,
            (false, Some(dry)) if self.folk_rng.chance(0.5) => Some(dry),
            (false, _) => Some(closets[self.folk_rng.range(0, closets.len() as i32) as usize]),
        };
        // What Hollowmere's restorations add to Hask's board: a trip each, when it is mended.
        let extras: Vec<Task> = [
            (Restoration::Lanterns, Task::Scout { depth: trip }),
            (Restoration::Stair, Task::Unscathed { depth: trip }),
        ]
        .into_iter()
        .filter(|&(r, _)| self.restored(r))
        .map(|(_, task)| task)
        .collect();
        let task = if !extras.is_empty() && (task.is_none() || self.folk_rng.chance(0.5)) {
            Some(extras[self.folk_rng.range(0, extras.len() as i32) as usize])
        } else {
            task
        };
        task.map(Bounty::offer)
    }

    fn accept_bounty(&mut self) {
        let Some(b) = self.bounty.as_mut().filter(|b| b.stage == Stage::Offered) else { return };
        b.stage = Stage::Taken;
        b.hits = self.hits_taken;
        let b = *b;
        self.log(format!("Bounty taken: {}. {} gold on your return.", b.task.short(), b.reward), SKYBLUE);
        self.say_bounty(bounty::accepted(&b));
    }

    /// Pays what Hask owes, then he posts the next.
    fn collect_bounty(&mut self) {
        let Some(b) = self.bounty.filter(|b| b.stage == Stage::Done) else { return };
        self.gold += b.reward;
        self.bounty = None;
        self.sound(Sfx::Coin);
        self.log(format!("Captain Hask pays you {} gold.", b.reward), GOLD);
        if b.curio {
            self.hand_over_curio(b.reward);
        }
        let said = self.bounty_talk();
        self.say_bounty(said);
    }

    /// Hask's curio for a hard bounty, drawn from the shared pool with a stream of its
    /// own (so it leaves the dungeon as it was). It goes into the pouch if there is
    /// room, else he sets it at the lamplighter's feet to choose over. The pool can be
    /// dry by then, in which case the gold is all there is.
    fn hand_over_curio(&mut self, salt: i32) {
        let mut rng = Rng::new(self.town_seed ^ 0xBA_17 ^ (u64::from(self.town_visits) << 16) ^ salt as u64);
        // Hask wouldn't pay anyone in cursed goods.
        let Some(id) = self.draw_curio(&mut rng, false) else { return };
        if self.curios.len() < curio::MAX_CARRIED && !self.has_curio(id) {
            self.take_curio(id);
        } else {
            let pos = self.actors[0].pos;
            self.items.push(Item { kind: ItemKind::Curio(id), pos });
            self.log(format!("Your pouch is full, so Captain Hask sets {} at your feet.", id.curio().name), PURPLE);
        }
    }

    /// Arriving in town: an offer left untaken lapses, and a bounty finished is owed.
    fn bounty_arrival(&mut self) {
        match self.bounty {
            Some(b) if b.stage == Stage::Offered => self.bounty = None,
            Some(mut b) if b.stage == Stage::Taken && b.reached => {
                b.stage = Stage::Done;
                self.bounty = Some(b);
            }
            _ => {}
        }
        if self.bounty.is_some_and(|b| b.stage == Stage::Done) {
            self.log("Captain Hask has gold waiting for you.", SKYBLUE);
        }
    }

    /// Notices a bounty being met, as it happens below.
    fn check_bounty(&mut self) {
        let Some(mut b) = self.bounty.filter(|b| b.stage == Stage::Taken) else { return };
        match b.task {
            Task::ClearCloset { depth, closet } if depth == self.depth && !self.closet_stirs(depth, closet) => {
                b.stage = Stage::Done;
                self.log("The closet is quiet. Captain Hask will want to hear of it.", SKYBLUE);
                self.sound(Sfx::Coin);
            }
            Task::Unscathed { .. } if self.depth > 0 && self.hits_taken > b.hits => {
                self.bounty = None;
                self.log("You take a blow, and Captain Hask's bounty is forfeit.", RED);
                return;
            }
            Task::LightBraziers { depth }
                if depth == self.depth && self.map.braziers_lit().0 == self.map.braziers.len() =>
            {
                b.stage = Stage::Done;
                self.log("Every brazier burns. Captain Hask will want to hear of it.", SKYBLUE);
                self.sound(Sfx::Coin);
            }
            Task::NoDrink { depth } if self.depth >= depth && !b.reached => {
                b.reached = true;
                self.log("Deep enough for the Captain. Now back up, with your potions still corked.", SKYBLUE);
            }
            Task::Scout { depth } | Task::Unscathed { depth } if self.depth >= depth && !b.reached => {
                b.reached = true;
                self.log("Deep enough for the Captain. Now back up to tell him of it.", SKYBLUE);
            }
            _ => return,
        }
        self.bounty = Some(b);
    }

    pub fn end_talk(&mut self) {
        self.talk = None;
        self.sound(Sfx::MenuBack);
        self.hold_after_talk = true;
    }

    fn tier(&self, slot: Slot) -> u8 {
        match slot {
            Slot::Weapon => self.weapon,
            Slot::Armor => self.armor,
        }
    }

    pub fn gear_bonus(&self, slot: Slot) -> i32 {
        townsfolk::gear(slot, self.tier(slot)).map_or(0, |g| g.bonus)
    }

    pub fn gear_name(&self, slot: Slot) -> Option<&'static str> {
        townsfolk::gear(slot, self.tier(slot)).map(|g| g.name)
    }

    pub fn stock(&self, ware: Ware) -> Stock {
        if ware == Ware::Potion && self.vowed(Vow::DryFlask) {
            return Stock::Foresworn;
        }
        if let Ware::Gear(i) = ware {
            let gear = &townsfolk::GEAR[i];
            let have = self.tier(gear.slot);
            if have >= gear.tier {
                return Stock::Owned;
            }
            if have + 1 < gear.tier {
                let needed = townsfolk::gear(gear.slot, gear.tier - 1).map_or("", |g| g.name);
                return Stock::Locked(needed);
            }
        }
        if ware == Ware::Potion && self.potions >= self.potion_cap() {
            Stock::Full
        } else if self.gold < self.price(ware) {
            Stock::TooDear
        } else {
            Stock::Available
        }
    }

    /// Most potions that can be carried at once.
    pub fn potion_cap(&self) -> i32 {
        POTION_CAP
    }

    /// What `ware` costs now: its list price, less Mara's discount once the Warden is laid to
    /// rest (rounded to the nearest coin).
    pub fn price(&self, ware: Ware) -> i32 {
        let list = ware.price();
        if self.has(QUEST.boss.slain) { (list * (100 - townsfolk::WARDEN_DISCOUNT) + 50) / 100 } else { list }
    }

    pub fn buy(&mut self, ware: Ware) -> Result<String, String> {
        let refusal = match self.stock(ware) {
            Stock::Owned => Some("You already have that.".to_string()),
            Stock::Locked(needed) => Some(format!("You'll need the {needed} first.")),
            Stock::Foresworn => Some("You swore off potions. Mara keeps them on the shelf.".to_string()),
            Stock::TooDear => Some(format!("You can't afford the {}.", ware.name())),
            Stock::Full => Some(format!("You can't carry more than {} potions.", self.potion_cap())),
            Stock::Available => None,
        };
        if let Some(refusal) = refusal {
            self.sound(Sfx::Denied);
            return Err(refusal);
        }
        let price = self.price(ware);
        self.gold -= price;
        self.hearsay.spend(self.gold);
        self.sound(Sfx::Purchase);
        match ware {
            Ware::Potion => self.potions += 1,
            Ware::Gear(i) => {
                let gear = &townsfolk::GEAR[i];
                match gear.slot {
                    Slot::Weapon => self.weapon = gear.tier,
                    Slot::Armor => self.armor = gear.tier,
                }
                self.hearsay.note(Fact::Armed, gear.name);
            }
        }
        let text = format!("You buy the {} for {price} gold.", ware.name());
        self.log(text.clone(), GOLD);
        Ok(text)
    }

    // ---------------------------------------------------------------- shared actions

    pub(crate) fn occupant(&self, p: IVec2) -> Option<usize> {
        self.actors.iter().position(|a| a.alive && a.pos == p && a.down <= 0.0)
    }

    /// Moves actor `i` by `d`, attacks whoever is there, or opens the door
    /// there. Returns whether it acted.
    fn try_act(&mut self, i: usize, d: IVec2) -> bool {
        let from = self.actors[i].pos;
        let to = from + d;
        if i == 0 && d.x * d.y == 0 && self.map.secret_at(to).is_some() {
            return self.strike_wall(to, d);
        }
        if i == 0 && self.map.decor(to).def().opens.is_some() {
            self.open_chest(to);
            return true;
        }
        if self.map.tile(to) == Tile::Door && self.map.can_path(from, d) {
            return self.opens_doors(i) && self.open_door(i, to);
        }
        if !self.map.can_step(from, d) {
            return false;
        }
        if d.x != 0 {
            self.actors[i].flip = d.x < 0;
        }
        if let Some(n) = self.npc_at(to) {
            if i == 0 {
                self.stride = None;
                self.talk_to(n);
                self.actors[0].cooldown = 0.2;
                return true;
            }
            return false;
        }
        if let Some(w) = self.walker_at(to) {
            if i != 0 {
                return false;
            }
            // Passers-by make way: they swap places with the player.
            let walker = &mut self.walkers[w];
            walker.pos = from;
            walker.timer = walker.timer.max(0.6);
            if walker.hush <= 0.0 {
                walker.hush = REMARK_GAP;
                let remarks = walker.kind().remarks;
                let line = remarks[self.folk_rng.range(0, remarks.len() as i32) as usize];
                self.log(line, LIGHTGRAY);
            }
        }
        // Nothing but the lamplighter steps onto a crack that is about to flare, or flaring.
        if i != 0 && self.map.decor(to) == map::Decor::Embers && map::ember_phase(to, self.time) != map::Ember::Dormant
        {
            return false;
        }
        let stats = self.actors[i].kind.stats();
        match self.occupant(to) {
            // Monsters fight the player, and each other only across a quarrel.
            Some(_) if i == 0 && self.hands_full() => false,
            Some(j) if self.hostile(i, j) => {
                if i == 0 {
                    self.stride = None;
                }
                self.actors[i].cooldown = stats.attack_delay;
                self.attack(i, j);
                true
            }
            Some(_) => false,
            None => {
                let wading = self.map.tile(to) == Tile::Water && !self.actors[i].kind.swims();
                let laden = i == 0 && self.hands_full();
                let slow = if wading || laden || self.actors[i].slowed > 0.0 { WATER_SLOWDOWN } else { 1.0 };
                // Diagonal steps cover sqrt(2) tiles, so they take that much longer:
                // moving diagonally is never faster than moving straight.
                let length = d.as_vec2().length();
                let delay = stats.move_delay * slow * length;
                self.actors[i].pos = to;
                self.actors[i].cooldown = delay;
                self.actors[i].step_speed = length / delay;
                if i == 0 {
                    if wading {
                        self.events.push(Event::Hint(Hint::Water));
                    }
                    self.step_sound(if wading { Sfx::Splash } else { Sfx::Step }, stats.move_delay * slow);
                    self.on_player_moved();
                } else {
                    self.scorch_if_flaring(i);
                }
                true
            }
        }
    }

    /// The lamplighter strikes the cracked wall at `at`. It takes `map::SECRET_BLOWS`
    /// blows to break; then it crumbles and the cache behind it lies open.
    fn strike_wall(&mut self, at: IVec2, d: IVec2) -> bool {
        let Some(k) = self.map.secrets.iter().position(|s| s.pos == at) else {
            return false;
        };
        let delay = self.actors[0].kind.stats().attack_delay;
        let p = &mut self.actors[0];
        p.cooldown = delay;
        p.bump = d.as_vec2() * 0.35;
        p.flip = if d.x != 0 { d.x < 0 } else { p.flip };
        self.stride = None;
        self.sound(Sfx::Swing);
        self.crack_wall(k, 1);
        true
    }

    /// Strikes cracked wall `k` as hard as `blows` of the lamplighter's; enough of them bring it down.
    fn crack_wall(&mut self, k: usize, blows: u8) {
        let at = self.map.secrets[k].pos;
        let grit = Color::from_rgba(150, 150, 160, 255);
        self.map.secrets[k].hits += blows;
        let hits = self.map.secrets[k].hits;
        if hits < map::SECRET_BLOWS {
            self.sound_at(Sfx::WallCrack, at);
            self.burst(at.as_vec2(), grit, 6);
            self.shake = self.shake.max(0.1);
            let line = if hits == 1 { "Dust sifts from the crack." } else { "The wall groans. One more blow." };
            self.log(line, LIGHTGRAY);
        } else {
            let broken = self.map.secrets.remove(k);
            self.map.set(at, Tile::Floor);
            let i = self.map.idx(at);
            self.map.decor[i] = map::Decor::Rubble;
            self.sound_at(Sfx::WallBreak, at);
            self.burst(at.as_vec2(), grit, 22);
            self.shake = self.shake.max(0.3);
            let line = if broken.cache.is_empty() {
                "The wall crumbles. There's a way through."
            } else {
                "The wall crumbles, and a hollow lies open behind it."
            };
            self.log(line, GOLD);
        }
    }

    /// Whether actor `i` will open a shut door: the lamplighter, any monster on
    /// the hunt, and patrollers on their rounds. The rest wander only where
    /// the way is open.
    fn opens_doors(&self, i: usize) -> bool {
        let a = &self.actors[i];
        i == 0 || a.alert || a.patrol
    }

    /// Actor `i` heaves open the door at `at`, which takes it `DOOR_TIME`. A
    /// patroller pulls it shut again behind itself; one the lamplighter opens
    /// stays open, for patrollers to find.
    fn open_door(&mut self, i: usize, at: IVec2) -> bool {
        let d = at - self.actors[i].pos;
        self.map.set(at, Tile::OpenDoor);
        let (player, patrolling) = (i == 0, self.actors[i].patrol && !self.actors[i].alert);
        let marked = player && !self.has_curio(CurioId::NaveRibbon);
        if let Some(door) = self.map.doorway(at) {
            door.tampered |= marked;
            door.closing = if patrolling { DOOR_CLOSE_DELAY } else { 0.0 };
        }
        let a = &mut self.actors[i];
        a.cooldown = DOOR_TIME;
        a.bump = d.as_vec2() * 0.2;
        if d.x != 0 {
            a.flip = d.x < 0;
        }
        if player {
            self.stride = None;
            self.sound(Sfx::DoorOpen);
            self.events.push(Event::Hint(Hint::Door));
        } else {
            self.sound_at(Sfx::DoorOpen, at);
        }
        true
    }

    /// Doors patrollers opened swing shut once the doorway is clear.
    fn update_doors(&mut self, dt: f32) {
        for k in 0..self.map.doors.len() {
            let door = self.map.doors[k];
            if door.closing <= 0.0 {
                continue;
            }
            let closing = door.closing - dt;
            self.map.doors[k].closing = closing.max(0.0);
            if closing > 0.0 {
                continue;
            }
            let p = door.pos;
            let clear = self.occupant(p).is_none() && !self.items.iter().any(|it| it.pos == p);
            if self.map.tile(p) != Tile::OpenDoor {
                continue;
            }
            if !clear {
                self.map.doors[k].closing = 0.5; // Wait for the doorway to clear.
                continue;
            }
            self.map.set(p, Tile::Door);
            self.map.doors[k].tampered = false;
            self.sound_at(Sfx::DoorClose, p);
        }
    }

    /// The player starts a step taking `pace` seconds per tile walked straight.
    /// Setting off from a standstill sounds a footfall at once; mid-walk, only
    /// once the last one is `pace` behind. Like step cooldowns, the beat restarts
    /// on the frame a footfall lands, so straight walking gets one per step.
    fn step_sound(&mut self, sfx: Sfx, pace: f32) {
        if self.stride.is_none() || self.footfall <= 0.0 {
            self.sound(sfx);
            self.footfall = pace;
        }
        self.stride = Some((sfx, pace));
    }

    fn attack(&mut self, a: usize, t: usize) {
        if a != 0 && t != 0 {
            return self.rival_blow(a, t);
        }
        self.attack_for(a, t, (1, 1));
    }

    /// An attack dealing `num / den` of a normal blow's damage.
    fn attack_for(&mut self, a: usize, t: usize, (num, den): (i32, i32)) {
        // It is past hurting: only the falling stone is left of the fight.
        if self.actors[t].rage.is_some() {
            return;
        }
        let (mut lo, mut hi) = self.actors[a].atk;
        if a == 0 {
            let bonus = self.gear_bonus(Slot::Weapon);
            (lo, hi) = (lo + bonus, hi + bonus);
        }
        let crit = a == 0 && self.rng.chance(0.12);
        // A monster whose blow found no one is open: the first blow in is a punishing one.
        let punish = a == 0 && t != 0 && self.actors[t].exposed > 0.0 && !self.actors[t].punished;
        if punish {
            self.actors[t].punished = true;
        }
        // So is the first blow on a sleeper.
        let unaware = a == 0 && self.asleep(t);
        let punish = punish || unaware;
        let mut dmg = self.rng.range(lo, hi + 1) * if crit { 2 } else { 1 } * if punish { PUNISH } else { 1 };
        dmg = dmg * num / den;
        let block = if t == 0 { self.gear_bonus(Slot::Armor) } else { self.actors[t].kind.shell() };
        dmg = (dmg - block).max(1);
        // Whole in its mail, a caster with pillars to lose shrugs most of a blow off.
        let turned = (a == 0 && t != 0).then(|| self.mail(t)).flatten();
        if let Some(mail) = turned {
            dmg = (dmg / mail).max(1);
            self.events.push(Event::Hint(Hint::Mail));
        }
        // The whetstone sharpens blows both ways, rounding up.
        if (a == 0 || t == 0) && self.has_curio(CurioId::HeadsmansWhetstone) {
            let (num, den) = if a == 0 { WHETSTONE_GIVEN } else { WHETSTONE_TAKEN };
            dmg = (dmg * num + den - 1) / den;
        }
        // The dead burn the worse for a brazier's light.
        if self.actors[t].kind == Kind::Skeleton && self.map.brazier_light(self.actors[t].pos) {
            dmg += BRAZIER_BONUS;
        }
        let dir = (self.actors[t].pos - self.actors[a].pos).as_vec2().normalize_or_zero();
        self.actors[a].bump = dir * LUNGE;
        if a == 0 {
            self.sound(Sfx::Swing);
        }
        match (t == 0, crit) {
            (true, _) => self.sound(Sfx::Hurt),
            (false, true) => self.sound_at(Sfx::Crit, self.actors[t].pos),
            (false, false) if block > 0 || turned.is_some() => self.sound_at(Sfx::Deflect, self.actors[t].pos),
            (false, false) => self.sound_at(Sfx::Hit, self.actors[t].pos),
        }

        let spared = t == 0 && self.fleece_ready();
        if t == 0 {
            self.slain_by = Some(self.actors[a].kind);
            self.scorched = false;
            self.hits_taken += 1;
        } else {
            self.begin_closet_fight(t);
        }
        let target = &mut self.actors[t];
        target.hp -= dmg;
        let saved = spared && target.hp <= 0;
        if saved {
            target.hp = 1;
        }
        target.flash = FLASH_WHITE + FLASH_RED;
        // Driven back from the blow, and squashed along it.
        target.bump += dir * RECOIL;
        target.squash = dir;
        target.alert = true;
        target.lost = 0.0;
        let (at, kind, hp) = (target.draw, target.kind, target.hp);

        let (text, color) = match (t == 0, crit || punish) {
            (true, _) => (dmg.to_string(), Color::new(1.0, 0.35, 0.3, 1.0)),
            (false, true) => (format!("{dmg}!"), if punish { GOLD } else { ORANGE }),
            (false, false) => (dmg.to_string(), WHITE),
        };
        let color = if turned.is_some() { GRAY } else { color };
        self.float_text(at, text, color);
        if turned.is_some() {
            self.float_text(at, lore::MAIL_TURNS, LIGHTGRAY);
        }
        if punish {
            self.float_text(at, if unaware { lore::SLEEPER_STRUCK } else { lore::OPENING_STRUCK }, GOLD);
        }
        self.burst(at, kind.blood(), 6);
        if t == 0 {
            self.shake = 0.25;
            self.break_kneel();
            if hp > 0 && hp * 3 <= self.actors[0].max_hp && self.potions > 0 {
                self.events.push(Event::Hint(Hint::Faint));
            }
        }
        // The blow that ends the lamplighter has its own slow ending.
        if self.hit_feel && (hp > 0 || t != 0) {
            self.hitstop = self.hitstop.max(match (hp <= 0, crit) {
                (true, _) => HITSTOP_KILL,
                (false, true) => HITSTOP_CRIT,
                (false, false) => HITSTOP_HIT,
            });
        }
        if saved {
            self.fleece_spent.push(self.depth);
            self.float_text(at, "Lucky!", PURPLE);
            self.log("Pell's lucky fleece holds. You hang on at 1 HP.", PURPLE);
        }
        if a == 0 {
            self.struck(t);
        }
        if hp <= 0 {
            self.kill(t);
        } else if a == 0 && (crit || self.actors[t].exposed > 0.0) {
            // Crits, and punishing a whiffed blow, drive the monster back.
            self.knock_back(t, (self.actors[t].pos - self.actors[a].pos).signum(), KNOCKBACK_STAGGER);
        }
    }

    /// Shoves monster `t` one tile along `d`, breaking its wind-up and costing it
    /// `stagger` seconds. The shove has consequences where it lands:
    /// - into a wall, it takes `SLAM_DAMAGE` and loses `SLAM_STAGGER` longer;
    /// - into another monster, both are staggered that much longer;
    /// - into water, it is slowed for `WATER_SLOW_TIME` (see `on_knocked_to` for
    ///   this and anything else underfoot).
    ///
    /// The Warden gives no ground.
    fn knock_back(&mut self, t: usize, d: IVec2, stagger: f32) {
        let (from, to) = (self.actors[t].pos, self.actors[t].pos + d);
        // A swimmer can't be driven out of the water: the shore is as good as a wall to it.
        let shore = self.actors[t].kind.swims() && self.map.tile(to) != Tile::Water;
        if self.actors[t].kind.holds_ground() {
            return;
        }
        let walled = shore || !self.map.can_step(from, d);
        let blocker = self.occupant(to);
        let folk = self.npc_at(to).is_some();
        let slammed = stagger + SLAM_STAGGER;
        let a = &mut self.actors[t];
        a.windup = 0.0;
        a.shock = 0.0;
        a.shock_area.clear();
        a.exposed = 0.0;
        if walled || blocker.is_some() || folk {
            a.cooldown = a.cooldown.max(if folk { stagger } else { slammed });
        } else {
            a.pos = to;
            a.step_speed = KNOCKBACK_SPEED;
            a.cooldown = a.cooldown.max(stagger);
        }
        if walled {
            // Thrown at a cracked wall, it goes through.
            if let Some(k) = self.map.secrets.iter().position(|s| s.pos == to) {
                self.crack_wall(k, map::SECRET_BLOWS);
            }
            self.slam(t);
        } else if let Some(j) = blocker.filter(|&j| j != 0) {
            let other = &mut self.actors[j];
            other.windup = 0.0;
            other.exposed = 0.0;
            other.cooldown = other.cooldown.max(slammed);
            self.sound_at(Sfx::Hit, to);
        } else if blocker.is_none() && !folk {
            self.on_knocked_to(t, to);
        }
    }

    /// Monster `t` is thrown against a wall: it takes `SLAM_DAMAGE`.
    fn slam(&mut self, t: usize) {
        let target = &mut self.actors[t];
        target.hp -= SLAM_DAMAGE;
        target.flash = 0.15;
        let (at, hp, pos) = (target.draw, target.hp, target.pos);
        self.float_text(at, SLAM_DAMAGE.to_string(), ORANGE);
        self.sound_at(Sfx::Hit, pos);
        self.burst(at, self.actors[t].kind.blood(), 4);
        if hp <= 0 {
            self.kill(t);
        }
    }

    /// Monster `t` has been thrown onto the tile `at` (which it now stands on).
    /// Water slows it; anything else a tile can do to whoever lands there, such as
    /// the Hollows' embers, goes here.
    fn on_knocked_to(&mut self, t: usize, at: IVec2) {
        if self.map.tile(at) == Tile::Water && !self.actors[t].kind.swims() {
            let a = &mut self.actors[t];
            a.slowed = WATER_SLOW_TIME;
            let draw = a.draw;
            self.sound_at(Sfx::Splash, at);
            self.burst(draw, Color::from_rgba(120, 170, 230, 255), 6);
        }
        self.scorch_if_flaring(t);
    }

    /// Burns actor `i` if it stands on an ember crack that is flaring just now.
    /// Called wherever an actor is put on a new tile, shoves and drags included.
    fn scorch_if_flaring(&mut self, i: usize) {
        let pos = self.actors[i].pos;
        if self.map.decor(pos).def().burns && map::ember_phase(pos, self.time) == map::Ember::Flaring {
            self.scorch(i);
        }
    }

    /// The cracks flare: everyone standing on one as it does is burned. Which
    /// cracks do, and when, is a matter of the clock alone (see `map::ember_phase`).
    fn update_embers(&mut self, dt: f32) {
        if self.map.theme.def().embers.is_none() {
            return;
        }
        let (from, to) = (self.time - dt, self.time);
        let me = self.actors[0].pos;
        let mut heard = false;
        for i in 0..self.actors.len() {
            let pos = self.actors[i].pos;
            let there = self.actors[i].alive && self.actors[i].down <= 0.0;
            if there && !self.dead && self.map.decor(pos).def().burns && map::ember_flared(pos, from, to) {
                self.scorch(i);
            }
        }
        // A flare near enough to hear, flaring or not under anyone.
        let reach = EMBER_HEARD;
        'near: for dy in -reach..=reach {
            for dx in -reach..=reach {
                let p = me + ivec2(dx, dy);
                if self.map.decor(p).def().burns && map::ember_flared(p, from, to) {
                    heard = true;
                    break 'near;
                }
            }
        }
        if heard {
            self.sounds.push((Sfx::EmberFlare, 1.0));
        }
    }

    /// An ember crack flares under actor `i`: a burn that fire's own way ignores
    /// armour, breaks a wind-up and costs a beat.
    fn scorch(&mut self, i: usize) {
        let dmg = EMBER_DAMAGE + (self.depth - 8).max(0) / 2;
        let a = &mut self.actors[i];
        a.hp -= dmg;
        a.flash = 0.15;
        a.windup = 0.0;
        a.cooldown = a.cooldown.max(KNOCKBACK_STAGGER);
        let (at, hp, kind) = (a.draw, a.hp, a.kind);
        self.float_text(at, dmg.to_string(), ORANGE);
        self.burst(at, Color::from_rgba(255, 140, 40, 255), 8);
        if i == 0 {
            self.scorched = true;
            self.sound(Sfx::Hurt);
            self.shake = self.shake.max(0.2);
            self.break_kneel();
            if hp > 0 && hp * 3 <= self.actors[0].max_hp && self.potions > 0 {
                self.events.push(Event::Hint(Hint::Faint));
            }
            self.log(format!("The cracks flare under you. {dmg} damage."), ORANGE);
        } else {
            self.sound_at(Sfx::EmberFlare, self.actors[i].pos);
        }
        if hp <= 0 {
            if i != 0 {
                self.log(format!("A {} burns up in the cracks.", kind.stats().name), LIGHTGRAY);
            }
            self.kill(i);
        }
    }

    fn kill(&mut self, t: usize) {
        self.fell_by(t, true);
    }

    /// Monster `t` dies at the hands of its own kind's rivals: it drops what it carried, but the
    /// lamplighter learns nothing by it.
    fn fell(&mut self, t: usize) {
        self.fell_by(t, false);
    }

    /// `t` dies; `mine` says whether that is the lamplighter's doing.
    fn fell_by(&mut self, t: usize, mine: bool) {
        if t == 0 {
            if !self.dead {
                self.dead = true;
                self.sound(Sfx::PlayerDeath);
                self.log("You die...", RED);
            }
            return;
        }
        let (kind, pos, at) = (self.actors[t].kind, self.actors[t].pos, self.actors[t].draw);
        let stats = kind.stats();
        if let Some(restless) = &stats.traits.restless {
            return self.lay_low(t, restless);
        }
        // Beaten down on its feet with pillars to spare, it does not go quietly.
        if self.actors[t].rage.is_some() || (!self.baited(t) && self.pillars_left(t)) {
            return self.go_berserk(t);
        }
        self.actors[t].alive = false;
        self.pack_lost_one(t);
        self.finish_closet_fight(t);
        self.sound_at(kind.death_sound(), pos);
        if self.actors[t].oiled.marked > 0.0 {
            self.grave_burst(pos);
        }
        if stats.traits.hatch.is_some() {
            self.burst(at, kind.blood(), 10);
            return;
        }
        if mine && !kind.is_brood() {
            self.kills += 1;
            self.note_kill(kind);
            self.hearsay.trip.slay(kind.id());
            self.log(format!("You slay the {}.", stats.name), LIGHTGRAY);
            self.feed_tallow();
        }
        self.burst(at, kind.blood(), 16);
        self.death_flair(at, kind);
        if kind != QUEST.boss.monster {
            self.ghosts.push(Ghost { kind, draw: at, flip: self.actors[t].flip, life: GHOST_LIFE });
        }
        if kind.stats().stain.is_some() {
            self.remains.push(Remains { kind, pos });
            if self.remains.len() > REMAINS_MAX {
                self.remains.remove(0);
            }
        }

        let roll = self.rng.f32();
        if kind == QUEST.boss.monster {
            // It reels and topples first; the relic falls when it hits the floor.
            self.reach(QUEST.boss.slain);
            self.shake = 0.4;
            self.fall = Some(Fall { kind, pos, draw: at, flip: self.actors[t].flip, age: 0.0, dropped: false });
            self.banner = Some(Banner { lines: QUEST.boss.fallen, icon: None, at: self.time });
            self.log(QUEST.boss.laid_to_rest, GOLD);
        } else if kind.is_brood() {
            // Nothing to loot from a mite.
        } else if roll < POTION_DROP * POTION_RATE {
            self.items.push(Item { kind: ItemKind::Potion, pos });
        } else if (POTION_DROP..GOLD_DROP).contains(&roll) {
            let amount = self.rng.range(1, 4) + self.depth;
            self.items.push(Item { kind: ItemKind::Gold(amount), pos });
        }

        if !mine {
            return;
        }
        self.xp += stats.xp;
        while self.xp >= self.xp_next() {
            self.xp -= self.xp_next();
            self.level += 1;
            let grow = &self.class().start;
            let (hp, atk) = (grow.hp_per_level, grow.atk_per_level);
            let p = &mut self.actors[0];
            p.max_hp += hp;
            p.hp = p.max_hp;
            p.atk = (p.atk.0 + atk, p.atk.1 + atk);
            let at = p.draw;
            self.float_text(at - vec2(0.0, 0.4), format!("LEVEL {}", self.level), GOLD);
            // An even ring of rising sparks; no dice, so it leaves the run's rolls alone.
            for k in 0..LEVEL_UP_SPARKS {
                let angle = k as f32 / LEVEL_UP_SPARKS as f32 * std::f32::consts::TAU;
                let vel = vec2(angle.cos(), angle.sin()) * 3.0 - vec2(0.0, 1.5);
                self.particles.push(Particle::dot(at + vec2(0.5, 0.5), vel, GOLD, 0.7));
            }
            self.level_up_at = Some(self.time);
            self.shake = self.shake.max(0.12);
            self.sound(Sfx::LevelUp);
            self.log(format!("You reach level {}! +{hp} health, +{atk} attack.", self.level), GOLD);
        }
    }

    /// Plays out the boss's fall: the relic drops when it hits the floor.
    fn update_fall(&mut self, dt: f32) {
        let Some(f) = &mut self.fall else { return };
        f.age += dt;
        let (age, dropped) = (f.age, f.dropped);
        if age >= FALL_DROP && !dropped {
            self.drop_from_robes();
        }
        if age >= FALL_END {
            self.fall = None;
        }
    }

    /// The relic and the boss's gold fall where it lies, with a clang and a cloud of dust.
    fn drop_from_robes(&mut self) {
        let Some(f) = &mut self.fall else { return };
        if f.dropped {
            return;
        }
        f.dropped = true;
        let (pos, at) = (f.pos, f.draw);
        let (base, per_depth) = QUEST.boss.gold;
        self.clapper = Clapper::Fallen;
        self.items.push(Item { kind: ItemKind::Gold(base + self.depth * per_depth), pos });
        self.sound_at(Sfx::Clapper, pos);
        self.shake = self.shake.max(0.3);
        self.log(QUEST.boss.drop, GOLD);
        // Dust rolls out low along the floor; no dice, so the run's rolls are untouched.
        for k in 0..FALL_DUST {
            let angle = k as f32 / FALL_DUST as f32 * std::f32::consts::TAU;
            let vel = vec2(angle.cos() * 3.5, angle.sin() * 1.2);
            let color = Color::new(0.55, 0.52, 0.48, 1.0);
            self.particles.push(Particle::dot(at + vec2(0.5, 0.8), vel, color, 0.6));
        }
    }

    /// Grave-tallow gives a little health back for a kill.
    fn feed_tallow(&mut self) {
        let p = &mut self.actors[0];
        let heal = TALLOW_KILL_HEAL.min(p.max_hp - p.hp);
        if self.curios.contains(&CurioId::GraveTallow) && p.hp > 0 && heal > 0 {
            p.hp += heal;
            let at = p.draw;
            self.float_text(at, format!("+{heal}"), GREEN);
        }
    }

    /// Writes a kill into Edric's records, and tells the player what it opened.
    fn note_kill(&mut self, kind: Kind) {
        let name = kind.stats().name;
        match self.records.note_kill(&records::kind_id(kind)) {
            Some(Unlocked::Entry) => self.log(format!("A new entry in Edric's records: the {name}."), SKYBLUE),
            Some(Unlocked::Numbers) => self.log(format!("Edric's records now give the {name}'s numbers."), SKYBLUE),
            Some(Unlocked::Note) => self.log(format!("Edric's records add a further line on the {name}."), SKYBLUE),
            None => {}
        }
    }

    /// Picks up a torn page: it goes into Edric's records.
    fn take_page(&mut self) {
        let Some(page) = self.records.next_page(self.depth) else {
            self.log("A torn page, too faded to read.", GRAY);
            return;
        };
        self.records.add_page(page.id);
        self.sound(Sfx::PotionPickup);
        self.log(
            format!("You find a torn page in a warden's hand: \"{}\". It joins Edric's records.", page.title),
            SKYBLUE,
        );
    }

    /// Lays a torn page in the middle of one of the level's shrines, now and then. It
    /// rolls its own dice so that levels and their monsters come out the same as they
    /// would without it, and ignores what has been found so far, so a daily descent
    /// holds the same pages for everyone (one found already is a faded one).
    fn place_page(&mut self) {
        let shrines = self.map.shrine_rooms();
        let mut rng = Rng::new(self.town_seed ^ (self.depth as u64).wrapping_mul(0x9E37_79B9) ^ 0x7A6E);
        if shrines.is_empty() || !rng.chance(PAGE_CHANCE) {
            return;
        }
        let (min, size) = shrines[rng.range(0, shrines.len() as i32) as usize];
        let pos = min + size / 2;
        if self.map.tile(pos) == Tile::Floor && !self.items.iter().any(|it| it.pos == pos) {
            self.items.push(Item { kind: ItemKind::Page, pos });
        }
    }

    /// Takes up the relic: a ring of sparks, a banner, and a marker in the HUD from now on.
    fn take_relic(&mut self) {
        self.reach(QUEST.relic.found);
        self.sound(Sfx::Clapper);
        self.log(QUEST.relic.taken, GOLD);
        let at = self.actors[0].draw;
        for k in 0..RELIC_SPARKS {
            let angle = k as f32 / RELIC_SPARKS as f32 * std::f32::consts::TAU;
            let vel = vec2(angle.cos(), angle.sin()) * 4.0 - vec2(0.0, 1.0);
            self.particles.push(Particle::dot(at + vec2(0.5, 0.5), vel, GOLD, 0.8));
        }
        self.shake = self.shake.max(0.15);
        self.banner = Some(Banner { lines: QUEST.relic.banner, icon: Some(QUEST.relic.sprite), at: self.time });
    }

    /// Whether the player is carrying the relic home.
    pub fn carrying_relic(&self) -> bool {
        self.has(QUEST.relic.found) && !self.has(QUEST.finale.reached)
    }

    /// Clears the boss's guards, steps up beside it and lays it to rest with
    /// one blow (for `--fall` screenshots).
    pub fn lay_boss_to_rest(&mut self) {
        let boss = QUEST.boss.monster;
        self.actors.retain(|a| a.kind == Kind::Player || a.kind == boss);
        let Some(w) = self.actors.iter().position(|a| a.kind == boss) else { return };
        let post = self.actors[w].pos;
        // Strike from the west where there's room, so it falls away to the east.
        let beside = [ivec2(-1, 0), ivec2(-1, 1), ivec2(-1, -1), ivec2(0, 1), ivec2(0, -1), ivec2(1, 0)]
            .map(|d| post + d)
            .into_iter()
            .find(|&p| self.map.tile(p).walkable());
        if let Some(at) = beside {
            self.arrive(at);
        }
        // Struck as if it lay under a pillar, so it goes quietly.
        self.actors[w].hp = 1;
        self.actors[w].reeling = 1.0;
        self.attack(0, w);
        self.actors.retain(|a| a.alive);
    }

    /// Ends the run where the player stands (the `--die` dev flag).
    pub fn die(&mut self) {
        self.actors[0].hp = 0;
        self.kill(0);
    }

    /// Wounds the player and starts a potion down, for screenshots of the drinking pose.
    pub fn drink_for_screenshot(&mut self) {
        self.potions = self.potions.max(1);
        self.actors[0].hp = self.actors[0].max_hp / 2;
        self.quaff();
    }

    /// Goes down after the relic and lifts it (for `--fall --take` screenshots).
    pub fn take_relic_for_screenshot(&mut self) {
        if self.clapper == Clapper::Fallen {
            self.descend();
        }
        if let Some(at) = self.items.iter().find(|it| it.kind == ItemKind::Relic).map(|it| it.pos) {
            self.arrive(at);
            self.handle_clapper();
        }
    }

    // ---------------------------------------------------------------- monsters

    /// Walled-up closets: a pack stirs behind its wall while the lamplighter is near,
    /// and brings the wall down when they pass close by.
    fn update_ambushes(&mut self) {
        let mut k = 0;
        while k < self.map.ambushes.len() {
            let ambush = &self.map.ambushes[k];
            let near = ambush.front.iter().map(|&p| self.flow[self.map.idx(p)]).min().unwrap_or(i32::MAX);
            if near <= AMBUSH_REACH {
                self.spring_ambush(k);
                continue;
            }
            let stirs = (self.time / AMBUSH_STIR) as i32 != (self.last_stir / AMBUSH_STIR) as i32;
            if near <= AMBUSH_TELL && stirs {
                // Only a wall in view, and only if anything is left alive behind it.
                let closet = ambush.closet;
                let seen: Vec<IVec2> = ambush.wall.iter().copied().filter(|&p| self.map.is_visible(p)).collect();
                if !seen.is_empty() && self.actors[1..].iter().any(|a| a.alive && a.closet == Some(closet)) {
                    self.sound_at(Sfx::WallCrack, seen[0]);
                    for p in seen {
                        self.sift_dust(p);
                    }
                }
            }
            k += 1;
        }
        self.last_stir = self.time;
    }

    /// Dust runs down the face of the wall at `at`. It rolls on `fx`, so it never
    /// changes the run.
    fn sift_dust(&mut self, at: IVec2) {
        for _ in 0..7 {
            let from = at.as_vec2() + vec2(0.1 + 0.8 * self.fx.f32(), 0.3 + 0.5 * self.fx.f32());
            let fall = vec2((self.fx.f32() - 0.5) * 0.4, 0.4 + 0.6 * self.fx.f32());
            let life = 0.6 + 0.5 * self.fx.f32();
            self.particles.push(Particle::dot(from, fall, Color::from_rgba(190, 180, 165, 255), life));
        }
    }

    /// Brings down the false wall of the level's `k`th ambush. The whole pack behind it
    /// is roused together, unless the Warden's keys hold them drowsing a while.
    fn spring_ambush(&mut self, k: usize) {
        let map::Ambush { closet, wall, .. } = self.map.ambushes.remove(k);
        for &p in &wall {
            self.map.set(p, Tile::Floor);
            let i = self.map.idx(p);
            self.map.decor[i] = map::Decor::Rubble;
            self.burst(p.as_vec2(), Color::from_rgba(150, 150, 160, 255), 16);
        }
        self.sound_at(Sfx::WallBreak, wall[0]);
        self.shake = self.shake.max(0.35);
        // The way in is open now: the pack needs it in the flow it follows.
        self.flow_origin = no_flow();
        self.refresh_view();
        let pack: Vec<usize> =
            (1..self.actors.len()).filter(|&i| self.actors[i].alive && self.actors[i].closet == Some(closet)).collect();
        if pack.is_empty() {
            return;
        }
        self.log("The wall comes down. Something was waiting behind it!", ORANGE);
        self.hearsay.trip.ambushed = true;
        if self.has_curio(CurioId::WardensKeys) {
            return;
        }
        self.sound_at(Sfx::Alert, wall[0]);
        for &i in &pack {
            let wait = AMBUSH_START.0 + AMBUSH_START.1 * self.rng.f32();
            let a = &mut self.actors[i];
            (a.lurking, a.alert, a.lost, a.cooldown) = (false, true, 0.0, wait);
            let at = a.draw - vec2(0.0, 0.3);
            self.float_text(at, "!", YELLOW);
        }
        self.begin_closet_fight(pack[0]);
        self.events.push(Event::Hint(Hint::Closet));
    }

    fn update_monsters(&mut self, dt: f32) {
        let ppos = self.actors[0].pos;
        for i in 1..self.actors.len() {
            if self.dead {
                break;
            }
            if !self.actors[i].alive {
                continue;
            }
            if self.actors[i].rage.is_some() {
                self.thrash(i, dt);
                continue;
            }
            if let Some(hatch) = self.actors[i].kind.stats().traits.hatch {
                self.actors[i].hatch -= dt;
                if self.actors[i].hatch <= 0.0 {
                    self.hatch(i, &hatch);
                }
                continue;
            }
            if self.actors[i].submerged {
                self.eel_lurk(i, dt);
                continue;
            }
            if self.sleep_on(i, dt) || self.lie_or_stand(i, dt) {
                continue;
            }
            let stats = self.actors[i].kind.stats();
            let pos = self.actors[i].pos;
            let to_player = ppos - pos;
            let (roused, lurking) = (self.actors[i].alert, self.actors[i].lurking);
            // Clover's collar: monsters only notice the lamplighter from nearer.
            // The cracked lens throws its light far: whatever it reaches sees the lamplighter.
            let lens = self.has_curio(CurioId::CrackedLens);
            let sight = if lens { stats.sight.max(FOV_RADIUS) } else { stats.sight };
            let reach =
                if roused || !self.has_curio(CurioId::CloversCollar) { sight } else { (sight - COLLAR_SHRINK).max(1) };
            let memory = if lens { stats.memory * LENS_TRAIL } else { stats.memory };
            let mut sees = self.map.is_visible(pos) && to_player.abs().max_element() <= reach;
            // The Warden's keys: a closet pack takes a while to stir at the sight of you.
            if lurking && !roused && self.has_curio(CurioId::WardensKeys) {
                let a = &mut self.actors[i];
                if sees {
                    a.rousing += dt;
                    sees = a.rousing >= KEYS_WAKE;
                } else {
                    a.rousing = (a.rousing - dt).max(0.0);
                }
            }

            let a = &mut self.actors[i];
            a.cooldown -= dt;
            a.chain_ready -= dt;
            a.cleave_ready -= dt;
            a.lob_ready -= dt;
            a.lay_ready -= dt;
            a.shock_ready -= dt;
            let noticed = sees && !a.alert;
            let mut roused = false;
            if sees {
                a.alert = true;
                roused = std::mem::take(&mut a.lurking);
                a.lost = 0.0;
            } else if a.alert {
                a.lost += dt;
                // Some, once roused, never let the trail go.
                a.alert = a.lost < memory || stats.traits.relentless;
            }
            let (alert, ready, at) = (a.alert, a.cooldown <= 0.0, a.draw);
            if roused {
                self.begin_closet_fight(i);
                self.events.push(Event::Hint(Hint::Closet));
            }
            if noticed {
                self.actors[i].route.clear();
                self.float_text(at - vec2(0.0, 0.3), "!", YELLOW);
                self.sound_at(Sfx::Alert, pos);
            } else if !alert && self.actors[i].patrol {
                self.check_doors(i, stats.sight);
            }
            // Frozen by the lamp's frost, though what it has already thrown still lands.
            if self.actors[i].oiled.frozen > 0.0 && self.actors[i].lob <= 0.0 {
                continue;
            }
            if self.actors[i].windup > 0.0 {
                self.actors[i].windup -= dt;
                if self.actors[i].windup <= 0.0 {
                    self.strike(i);
                }
                continue;
            }
            if self.actors[i].chain > 0.0 {
                self.actors[i].chain -= dt;
                if self.actors[i].chain <= 0.0 {
                    self.lash(i);
                }
                continue;
            }
            if self.actors[i].cleave > 0.0 {
                self.actors[i].cleave -= dt;
                if self.actors[i].cleave <= 0.0 {
                    self.sweep(i);
                }
                continue;
            }
            if self.actors[i].lob > 0.0 {
                self.actors[i].lob -= dt;
                if self.actors[i].lob <= 0.0 {
                    self.splash(i);
                }
                continue;
            }
            if self.actors[i].lay > 0.0 {
                self.actors[i].lay -= dt;
                if self.actors[i].lay <= 0.0 {
                    self.lay_sac(i);
                }
                continue;
            }
            if self.play_part(i, sees, dt) || self.go_to_niche(i) {
                continue;
            }
            // The rat-bone charm: rats keep their distance, and fight only cornered.
            if alert
                && self.actors[i].kind == Kind::Rat
                && to_player.abs().max_element() <= CHARM_RANGE
                && self.has_curio(CurioId::RatBoneCharm)
                && let Some(step) = self.flee_step(i)
            {
                if ready {
                    self.try_act(i, step);
                }
                continue;
            }
            if self.actors[i].shock > 0.0 {
                self.actors[i].shock -= dt;
                if self.actors[i].shock <= 0.0 {
                    self.discharge(i);
                }
                continue;
            }
            if alert && sees && self.actors[i].kind.shocks() && self.actors[i].exposed <= 0.0 && self.charge_shock(i) {
                continue;
            }
            // Next to the player: wind up a blow at their tile rather than striking
            // at once, so they get a moment to step out of the way. The wind-up
            // starts as recovery runs out, so the blow lands when it would have.
            let primed = self.actors[i].cooldown <= stats.windup;
            let close = alert && to_player.abs().max_element() <= 1 && self.map.can_step(pos, to_player);
            // A cleave doesn't wait on recovery: it can follow straight on from a blow
            // that lands, though not from one that whiffed and left an opening.
            if alert && self.bring_one_down(i, dt) {
                continue;
            }
            let a = &self.actors[i];
            if close && a.kind.cleaves() && a.cleave_ready <= 0.0 && a.exposed <= 0.0 {
                self.heave(i, to_player);
                continue;
            }
            if close && primed {
                let a = &mut self.actors[i];
                a.windup = stats.windup;
                a.windup_dir = to_player;
                if to_player.x != 0 {
                    a.flip = to_player.x < 0;
                }
                self.events.push(Event::Hint(Hint::WindUp));
                continue;
            }
            if !ready {
                continue;
            }

            if alert {
                if (sees || self.topples(i).is_some()) && self.actors[i].kind.casts_chain() && self.cast_chain(i) {
                    continue;
                }
                if sees && let Some(lob) = self.actors[i].kind.stats().traits.lob {
                    if self.start_lob(i, &lob) {
                        continue;
                    }
                    // It holds its ground while it has a shot at range: the lamplighter must come to it.
                    let range = to_player.abs().max_element();
                    if (2..=lob.range).contains(&range) && self.map.clear_line(pos, ppos) {
                        self.actors[i].cooldown = 0.15;
                        continue;
                    }
                }
                if sees
                    && let Some(lay) = self.actors[i].kind.stats().traits.lay
                    && self.start_lay(i, &lay)
                {
                    continue;
                }
                if self.actors[i].kind.swims() {
                    if !self.swim_toward(i, ppos) {
                        self.actors[i].cooldown = 0.2; // At the nearest water, or blocked.
                    }
                    continue;
                }
                if let Some(step) = self.flow_step(pos)
                    && self.try_act(i, step)
                {
                    continue;
                }
                self.actors[i].cooldown = 0.2; // Blocked; try again shortly.
            } else if self.actors[i].kind.swims() {
                // Lost the trail: slip back under and patrol again.
                self.actors[i].submerged = true;
                self.actors[i].cooldown = 0.3;
            } else if self.actors[i].patrol {
                self.patrol(i);
            } else {
                // Sentinels stand their post and closet packs lie in wait until
                // roused; the rest wander.
                let traits = &self.actors[i].kind.stats().traits;
                let stays = traits.sentinel || traits.restless.is_some() || self.actors[i].lurking;
                if !stays && self.rng.chance(0.6) {
                    let dir = DIRS8[self.rng.range(0, 8) as usize];
                    self.try_act(i, dir);
                }
                self.actors[i].cooldown = stats.move_delay + 0.4 + self.rng.f32() * 1.6;
            }
        }
    }

    /// A step that takes actor `i` farther from the lamplighter: the open one that
    /// gains the most ground, if any gains any.
    fn flee_step(&self, i: usize) -> Option<IVec2> {
        let (pos, ppos) = (self.actors[i].pos, self.actors[0].pos);
        let away = |p: IVec2| (p - ppos).length_squared();
        DIRS8
            .into_iter()
            .filter(|&d| {
                self.map.can_step(pos, d)
                    && self.occupant(pos + d).is_none()
                    && self.npc_at(pos + d).is_none()
                    && away(pos + d) > away(pos)
            })
            .max_by_key(|&d| away(pos + d))
    }

    // ---------------------------------------------------------------- eels

    /// A submerged eel patrols its lake unseen. While the player is at the water's
    /// edge or in it, it stalks them under the surface, then bursts out when they
    /// come within its `surface_range`.
    fn eel_lurk(&mut self, i: usize, dt: f32) {
        let ppos = self.actors[0].pos;
        let a = &mut self.actors[i];
        a.cooldown -= dt;
        a.shock_ready -= dt;
        a.alert = false;
        let pos = a.pos;
        let surface = a.kind.stats().traits.swims.map_or(0, |w| w.surface_range);
        if (ppos - pos).abs().max_element() <= surface {
            self.surface(i);
            return;
        }
        if self.actors[i].cooldown > 0.0 {
            return;
        }
        let stats = self.actors[i].kind.stats();
        // Only worth tracing the lake when the player is anywhere near it.
        let stalking = (ppos - pos).abs().max_element() <= FOV_RADIUS + 3
            && self.map.water_body(pos).iter().any(|&t| (t - ppos).abs().max_element() <= 1);
        let moved = stalking && self.swim_toward(i, ppos);
        if !moved {
            let dir = DIRS8[self.rng.range(0, 8) as usize];
            if self.map.tile(pos + dir) == Tile::Water && self.rng.chance(0.7) {
                self.try_act(i, dir);
            }
        }
        if !stalking {
            self.actors[i].cooldown += 0.3 + self.rng.f32() * 0.6;
        } else if !moved {
            self.actors[i].cooldown = stats.move_delay;
        }
    }

    /// The eel bursts out of the water at the player's feet, with a moment's grace
    /// before it strikes.
    fn surface(&mut self, i: usize) {
        let a = &mut self.actors[i];
        a.submerged = false;
        a.alert = true;
        a.lost = 0.0;
        a.cooldown = 0.4;
        a.shock_ready = a.shock_ready.max(0.9);
        let (at, pos) = (a.draw, a.pos);
        self.float_text(at - vec2(0.0, 0.3), "!", YELLOW);
        self.sound_at(Sfx::Splash, pos);
        self.sound_at(Sfx::Alert, pos);
        self.burst(at, Color::from_rgba(150, 200, 230, 255), 12);
        self.log("Something surges up out of the water!", SKYBLUE);
    }

    /// Steps eel `i` one tile through the water toward `target`: to a tile next to
    /// it if the lake reaches that far, otherwise to the nearest the lake gets.
    /// Returns whether it moved.
    fn swim_toward(&mut self, i: usize, target: IVec2) -> bool {
        let start = self.actors[i].pos;
        let gap = |p: IVec2| (p - target).abs().max_element();
        if gap(start) <= 1 {
            return false;
        }
        let mut parent = HashMap::from([(start, start)]);
        let mut queue = VecDeque::from([start]);
        let mut best = start;
        while let Some(p) = queue.pop_front() {
            for d in DIRS8 {
                let n = p + d;
                if self.map.tile(n) != Tile::Water
                    || !self.map.can_step(p, d)
                    || parent.contains_key(&n)
                    || self.occupant(n).is_some()
                {
                    continue;
                }
                parent.insert(n, p);
                if (n - target).as_vec2().length() < (best - target).as_vec2().length() {
                    best = n;
                }
                if gap(n) <= 1 {
                    best = n;
                    queue.clear();
                    break;
                }
                queue.push_back(n);
            }
        }
        if best == start {
            return false;
        }
        let mut at = best;
        while parent[&at] != start {
            at = parent[&at];
        }
        self.try_act(i, at - start)
    }

    /// The water a shocker at `from` would shock: the whole lake if it's a small one,
    /// otherwise the part within the shock's radius.
    pub fn shock_area(&self, from: IVec2, shock: &ShockSpec) -> Vec<IVec2> {
        let mut body = self.map.water_body(from);
        if body.len() > shock.small_lake {
            body.retain(|&p| (p - from).abs().max_element() <= shock.radius);
        }
        body
    }

    /// Eel `i` starts charging a shock if the player is wading where it would
    /// reach, and the shock is ready. The area is locked in as the charge begins.
    fn charge_shock(&mut self, i: usize) -> bool {
        let Some(shock) = self.actors[i].kind.stats().traits.shock else { return false };
        if self.actors[i].shock_ready > 0.0 {
            return false;
        }
        let area = self.shock_area(self.actors[i].pos, &shock);
        if !area.contains(&self.actors[0].pos) {
            return false;
        }
        let a = &mut self.actors[i];
        a.shock = shock.windup;
        a.shock_area = area;
        a.shock_ready = shock.cooldown;
        let at = a.pos;
        self.sound_at(shock.charge, at);
        true
    }

    /// A charged shock discharges through its area. It hurts the player if they
    /// are still wading in it; if they got out, it spends itself and leaves the eel
    /// stunned and open.
    fn discharge(&mut self, i: usize) {
        let Some(shock) = self.actors[i].kind.stats().traits.shock else { return };
        let area = std::mem::take(&mut self.actors[i].shock_area);
        self.actors[i].shock = 0.0;
        let (from, ppos) = (self.actors[i].pos, self.actors[0].pos);
        for &p in &area {
            let at = p.as_vec2() + 0.5;
            for _ in 0..2 {
                let angle = self.rng.f32() * std::f32::consts::TAU;
                let vel = vec2(angle.cos(), angle.sin()) * (1.0 + self.rng.f32() * 2.0);
                self.particles.push(Particle::dot(at, vel, Color::new(0.7, 0.95, 1.0, 1.0), 0.3));
            }
        }
        self.sound_at(shock.discharge, from);
        let stats = self.actors[i].kind.stats();
        if !area.contains(&ppos) {
            let a = &mut self.actors[i];
            a.cooldown = stats.attack_delay + WHIFF_RECOVERY;
            a.exposed = a.cooldown;
            self.float_text(from.as_vec2(), "fizzle", LIGHTGRAY);
            return;
        }
        self.attack_for(i, 0, shock.damage);
        self.actors[i].cooldown = stats.attack_delay;
        self.shake = self.shake.max(0.35);
        if self.dead {
            return;
        }
        let p = &mut self.actors[0];
        p.cooldown = p.cooldown.max(shock.stagger);
        self.log(shock.catch, RED);
        self.hearsay.trip.shocked = true;
    }

    /// A patroller looks for doors the lamplighter has left open within its
    /// sight. Finding one, it knows someone has passed and goes hunting.
    fn check_doors(&mut self, i: usize, sight: i32) {
        let pos = self.actors[i].pos;
        let Some(k) = self.map.doors.iter().position(|d| {
            d.tampered
                && self.map.tile(d.pos) == Tile::OpenDoor
                && (d.pos - pos).abs().max_element() <= sight
                && self.map.clear_line(pos, d.pos)
        }) else {
            return;
        };
        self.map.doors[k].tampered = false;
        let a = &mut self.actors[i];
        a.alert = true;
        a.lost = -DOOR_SUSPICION;
        a.route.clear();
        let (at, name) = (a.draw, a.kind.stats().name);
        if self.map.is_visible(pos) {
            self.float_text(at - vec2(0.0, 0.3), "?", YELLOW);
            self.sound_at(Sfx::Alert, pos);
            self.log(format!("The {name} finds a door standing open, and comes looking."), ORANGE);
        }
    }

    /// A patroller's round: it walks to a stop somewhere on the level, stands
    /// there a while, then sets off for the next, opening doors on the way.
    fn patrol(&mut self, i: usize) {
        let pos = self.actors[i].pos;
        let stats = self.actors[i].kind.stats();
        let next = self.actors[i].route.first().copied();
        let Some(next) = next.filter(|&n| (n - pos).abs().max_element() == 1) else {
            // At the stop (or knocked off the way): look about, then plan the next leg.
            let had_route = !self.actors[i].route.is_empty();
            self.actors[i].route = self.patrol_route(pos);
            let (lo, hi) = PATROL_PAUSE;
            self.actors[i].cooldown = if had_route { 0.3 } else { lo + self.rng.f32() * (hi - lo) };
            return;
        };
        if self.try_act(i, next - pos) {
            let a = &mut self.actors[i];
            if a.pos == next {
                a.route.remove(0);
                a.cooldown *= PATROL_PACE;
                a.step_speed /= PATROL_PACE;
            }
        } else {
            // Someone's in the way: wait a moment, and now and then give up on this stop.
            self.actors[i].cooldown = stats.move_delay + 0.3;
            if self.rng.chance(0.2) {
                self.actors[i].route.clear();
            }
        }
    }

    /// A way from `from` to a fresh stop on a patrol round: somewhere in a
    /// room on worked-stone levels, anywhere open in the caves, but not in a
    /// monster closet and not too close.
    fn patrol_route(&mut self, from: IVec2) -> Vec<IVec2> {
        let map = &self.map;
        let stop = (0..30).find_map(|_| {
            let p = if map.rooms.is_empty() {
                map.random_tile(&mut self.rng, |t| t == Tile::Floor)?
            } else {
                let (min, size) = map.rooms[self.rng.range(0, map.rooms.len() as i32) as usize];
                min + ivec2(self.rng.range(0, size.x), self.rng.range(0, size.y))
            };
            let ok = map.tile(p).walkable() && !map.in_closet(p) && (p - from).abs().max_element() >= 8;
            ok.then_some(p)
        });
        stop.map_or_else(Vec::new, |stop| self.way_to(from, stop))
    }

    /// The way from `from` to `stop`, next step first; empty if there is none.
    fn way_to(&self, from: IVec2, stop: IVec2) -> Vec<IVec2> {
        let map = &self.map;
        let dist = map.distances(stop);
        if dist[map.idx(from)] == i32::MAX {
            return Vec::new();
        }
        let mut route = Vec::new();
        let mut at = from;
        while at != stop {
            let here = dist[map.idx(at)];
            let Some(d) = DIRS8.into_iter().find(|&d| map.can_path(at, d) && dist[map.idx(at + d)] == here - 1) else {
                break;
            };
            at += d;
            route.push(at);
        }
        route
    }

    /// A monster's wound-up blow comes down: on the player if they're still on
    /// the tile it aimed at, otherwise it whiffs and the monster has to recover.
    fn strike(&mut self, i: usize) {
        let a = &mut self.actors[i];
        a.windup = 0.0;
        let (d, at) = (a.windup_dir, a.pos + a.windup_dir);
        // Whoever stands there now, if it is anyone it would strike: a quarrel's blow may find the lamplighter.
        if self.occupant(at).is_some_and(|j| self.hostile(i, j)) && self.try_act(i, d) {
            if self.actors[i].alive && self.actors[i].kind.flits() {
                self.flit_away(i);
            }
            return;
        }
        let a = &mut self.actors[i];
        a.cooldown = a.kind.stats().attack_delay + WHIFF_RECOVERY;
        a.exposed = a.cooldown;
        a.bump = d.as_vec2().normalize_or_zero() * LUNGE;
        self.sound_at(Sfx::Swing, at);
        self.float_text(at.as_vec2(), "miss", LIGHTGRAY);
        self.events.push(Event::Hint(Hint::Opening));
    }

    /// The tiles a chain cast from `from` toward `at` would sweep, nearest first:
    /// a straight line out to `reach`, stopped by walls and pillars.
    pub fn chain_path(&self, from: IVec2, at: IVec2, reach: i32) -> Vec<IVec2> {
        self.chain_path_through(from, at, reach, false)
    }

    /// A pillar of the boss's hall.
    pub fn pillar(&self, p: IVec2) -> bool {
        self.map.in_hall(p) && self.map.tile(p) == Tile::Wall
    }

    /// How many pillars still stand in the boss's hall.
    pub fn pillars_standing(&self) -> usize {
        let Some((min, size)) = self.map.hall else { return 0 };
        (0..size.y * size.x).filter(|&k| self.map.tile(min + ivec2(k % size.x, k / size.x)) == Tile::Wall).count()
    }

    /// What pillars do to monster `i`, if its chain brings them down.
    fn topples(&self, i: usize) -> Option<Topple> {
        self.actors[i].kind.stats().traits.chain.and_then(|c| c.topple)
    }

    /// What blows on monster `i` are divided by, while its mail is whole: it has pillars left to lose and isn't
    /// reeling under one.
    pub fn mail(&self, i: usize) -> Option<i32> {
        let mail = self.topples(i)?.mail;
        (self.actors[i].reeling <= 0.0 && self.pillars_standing() > 0).then_some(mail)
    }

    /// Whether monster `i` was beaten with its own pillars: it lies under one now, or enough have come down on it.
    fn baited(&self, i: usize) -> bool {
        self.actors[i].reeling > 0.0 || self.actors[i].crushed >= BAITED_PILLARS
    }

    /// Whether monster `i` still has pillars to bring down with it.
    fn pillars_left(&self, i: usize) -> bool {
        self.topples(i).is_some() && self.pillars_standing() > 0
    }

    /// The pillars of the hall, nearest monster `i` first.
    fn pillars_near(&self, i: usize) -> Vec<IVec2> {
        let Some((min, size)) = self.map.hall else { return Vec::new() };
        let from = self.actors[i].pos;
        let mut all: Vec<IVec2> =
            (0..size.y * size.x).map(|k| min + ivec2(k % size.x, k / size.x)).filter(|&p| self.pillar(p)).collect();
        all.sort_by_key(|&p| (p - from).length_squared());
        all
    }

    /// Monster `i` is beaten, but not by stone: it holds on at the last of its health and starts to thrash.
    fn go_berserk(&mut self, i: usize) {
        self.actors[i].hp = 1;
        if self.actors[i].rage.is_some() {
            return;
        }
        let falls = self.pillars_standing().max(RAGE_FALLS) as u8;
        let a = &mut self.actors[i];
        a.windup = 0.0;
        a.chain = 0.0;
        a.chain_path.clear();
        a.cleave = 0.0;
        a.cleave_arc.clear();
        a.exposed = 0.0;
        a.alert = true;
        a.rage = Some(Rage { falls, timer: 0.0, marks: Vec::new() });
        let at = a.draw;
        let sound = a.kind.stats().traits.chain.map(|c| c.sound);
        if let Some(sound) = sound {
            self.sound_at(sound, self.actors[i].pos);
        }
        self.shake = self.shake.max(0.5);
        self.float_text(at, lore::BERSERK, ORANGE);
        self.log(lore::WARDEN_BERSERK, ORANGE);
        self.mark_fall(i);
    }

    /// Aims the next fall: round a pillar while any stands, and always where the lamplighter is now.
    fn mark_fall(&mut self, i: usize) {
        let ppos = self.actors[0].pos;
        let mut marks: Vec<IVec2> = DIRS8[..4].iter().map(|&d| ppos + d).chain([ppos]).collect();
        if let Some(&p) = self.pillars_near(i).first() {
            marks.extend(DIRS8.iter().map(|&d| p + d).chain([p]));
        }
        marks.retain(|&p| self.map.tile(p).walkable() || self.pillar(p));
        if let Some(rage) = &mut self.actors[i].rage {
            rage.timer = RAGE_WARNING;
            rage.marks = marks;
        }
    }

    /// A berserk caster's turn: the marked stone comes down when its warning runs out. After the last, it falls.
    fn thrash(&mut self, i: usize, dt: f32) {
        let pillar = self.pillars_near(i).first().copied();
        let Some(rage) = &mut self.actors[i].rage else { return };
        rage.timer -= dt;
        if rage.timer > 0.0 {
            return;
        }
        rage.falls = rage.falls.saturating_sub(1);
        let (falls, marks) = (rage.falls, std::mem::take(&mut rage.marks));
        if let Some(p) = pillar {
            self.map.set(p, Tile::Floor);
            self.refresh_view();
        }
        for &p in &marks {
            self.burst(p.as_vec2(), GRAY, 6);
        }
        self.shake = self.shake.max(0.5);
        self.sound_at(Sfx::WallBreak, pillar.unwrap_or(self.actors[i].pos));
        self.actors[i].flash = FLASH_WHITE + FLASH_RED;
        if marks.contains(&self.actors[0].pos) {
            self.attack_for(i, 0, RAGE_DAMAGE);
            if !self.dead {
                self.log(lore::WARDEN_RUBBLE, RED);
            }
        }
        if self.dead {
            return;
        }
        if falls > 0 {
            return self.mark_fall(i);
        }
        // The last of it: whatever pillars there were are down, and so is the caster.
        for p in self.pillars_near(i) {
            self.map.set(p, Tile::Floor);
        }
        self.actors[i].rage = None;
        self.actors[i].hp = 0;
        self.kill(i);
    }

    /// Whether the lamplighter at `at` has a pillar between them and the caster `i`, so that a chain cast there now
    /// would bring it down.
    pub fn lures(&self, i: usize, at: IVec2) -> bool {
        let Some(spec) = self.actors[i].kind.stats().traits.chain.filter(|c| c.topple.is_some()) else { return false };
        let from = self.actors[i].pos;
        if !(2..=spec.reach).contains(&(at - from).abs().max_element()) {
            return false;
        }
        let path = self.chain_path_through(from, at, spec.reach, true);
        path.contains(&at) && path.iter().any(|&p| p != at && self.pillar(p))
    }

    /// A caster nobody has baited loses patience and casts at a pillar itself, so the fight shows what they are for.
    /// Returns whether monster `i` has started that cast.
    fn bring_one_down(&mut self, i: usize, dt: f32) -> bool {
        let Some(spec) = self.actors[i].kind.stats().traits.chain else { return false };
        let Some(topple) = spec.topple else { return false };
        if self.actors[i].crushed > 0 {
            return false;
        }
        self.actors[i].patient += dt;
        let a = &self.actors[i];
        if a.patient < topple.patience || a.chain_ready > 0.0 || a.cooldown > 0.0 || a.exposed > 0.0 {
            return false;
        }
        let Some((min, size)) = self.map.hall else { return false };
        let from = a.pos;
        let path = (0..size.y * size.x)
            .map(|k| min + ivec2(k % size.x, k / size.x))
            .filter(|&p| self.pillar(p) && (p - from).abs().max_element() <= spec.reach)
            .map(|p| (p, self.chain_path_through(from, p, spec.reach, true)))
            .filter(|(p, path)| path.contains(p))
            .min_by_key(|(p, _)| (*p - from).length_squared())
            .map(|(_, path)| path);
        let Some(path) = path else { return false };
        self.swing_chain(i, &spec, path);
        true
    }

    /// The pillar at `p` comes down on the chain's caster `i`. It lies open under it if the cast caught no one.
    fn topple(&mut self, i: usize, p: IVec2, topple: Topple, missed: bool) {
        self.map.set(p, Tile::Floor);
        let at = self.actors[i].draw;
        self.burst(p.as_vec2(), GRAY, 24);
        self.burst(at, GRAY, 24);
        self.shake = self.shake.max(0.6);
        if self.hit_feel {
            self.hitstop = self.hitstop.max(HITSTOP_KILL);
        }
        self.sound_at(Sfx::WallBreak, p);
        self.noise(p, 10);
        self.log(lore::WARDEN_BREAKS_PILLAR, ORANGE);
        self.refresh_view();
        let a = &mut self.actors[i];
        let crush = a.max_hp / topple.crush;
        a.hp -= crush;
        a.crushed += 1;
        a.flash = FLASH_WHITE + FLASH_RED;
        a.alert = true;
        if missed {
            a.reeling = topple.reel;
            a.cooldown = topple.reel;
            a.exposed = topple.reel;
            a.punished = false;
            a.windup = 0.0;
            a.cleave = 0.0;
            a.cleave_arc.clear();
        }
        let hp = a.hp;
        self.float_text(at, format!("{crush}!"), GOLD);
        self.float_text(at - vec2(0.0, 0.4), lore::PILLAR_CRUSHES, GOLD);
        if hp <= 0 {
            // Stone finished it: no thrashing, even if other pillars stand.
            self.actors[i].reeling = topple.reel;
            self.kill(i);
        } else if self.pillars_standing() == 0 {
            self.log(lore::WARDEN_MAIL_SPLIT, GOLD);
        }
    }

    /// [`Game::chain_path`], which `through` lets pass one pillar.
    fn chain_path_through(&self, from: IVec2, at: IVec2, reach: i32, through: bool) -> Vec<IVec2> {
        let dir = (at - from).as_vec2().normalize_or_zero();
        let mut path: Vec<IVec2> = Vec::new();
        let mut last = from;
        for k in 1..=reach * 4 {
            let p = from + (dir * k as f32 * 0.25).round().as_ivec2();
            if p == last {
                continue;
            }
            if (p - from).abs().max_element() > reach {
                break;
            }
            if !self.map.can_step(last, p - last) {
                // Into the one pillar, and out of its far side.
                let into = self.pillar(p) && !path.iter().any(|&q| self.pillar(q));
                let out = self.pillar(last) && self.map.tile(p).walkable();
                if !(through && (into || out)) {
                    break;
                }
            }
            path.push(p);
            last = p;
        }
        path
    }

    /// Monster `i` starts swinging its chain overhead to cast at the player, if
    /// they stand in the open within reach but not next to it, and the chain is
    /// ready. The cast is locked to the line it aims along when the swing starts.
    fn cast_chain(&mut self, i: usize) -> bool {
        let Some(spec) = self.actors[i].kind.stats().traits.chain else { return false };
        let (from, at) = (self.actors[i].pos, self.actors[0].pos);
        let range = (at - from).abs().max_element();
        if self.actors[i].chain_ready > 0.0 || !(2..=spec.reach).contains(&range) {
            return false;
        }
        let path = self.chain_path_through(from, at, spec.reach, spec.topple.is_some());
        if !path.contains(&at) {
            return false;
        }
        self.swing_chain(i, &spec, path);
        true
    }

    /// Monster `i` swings its chain overhead, to lash along `path` when the swing ends.
    fn swing_chain(&mut self, i: usize, spec: &ChainSpec, path: Vec<IVec2>) {
        let from = self.actors[i].pos;
        let aim = path.last().copied().unwrap_or(from);
        let a = &mut self.actors[i];
        a.chain = spec.windup;
        a.chain_path = path;
        a.chain_ready = spec.cooldown;
        if aim.x != from.x {
            a.flip = aim.x < from.x;
        }
        self.sound_at(spec.sound, from);
        self.events.push(Event::Hint(Hint::Chain));
    }

    /// A cast chain lashes out along its path. It strikes the player if they are
    /// still on the path and drags them to the caster's feet; otherwise it falls
    /// slack and the caster has to haul it back, leaving an opening.
    fn lash(&mut self, i: usize) {
        let path = std::mem::take(&mut self.actors[i].chain_path);
        self.actors[i].chain = 0.0;
        let (from, ppos) = (self.actors[i].pos, self.actors[0].pos);
        let topple = self.topples(i);
        let fallen = topple.and_then(|t| path.iter().find(|&&p| self.pillar(p)).map(|&p| (p, t)));
        if let Some((p, t)) = fallen {
            self.topple(i, p, t, !path.contains(&ppos));
            if !self.actors[i].alive {
                return;
            }
        }
        // Iron links rattle out along the whole path either way.
        for &p in &path {
            let vel = (p - from).as_vec2().normalize_or_zero() * 2.0 - vec2(0.0, 1.0);
            self.particles.push(Particle::dot(p.as_vec2() + 0.5, vel, GRAY, 0.4));
        }
        let Some(&end) = path.last() else { return };
        let stats = self.actors[i].kind.stats();
        let Some(spec) = stats.traits.chain else { return };
        if !path.contains(&ppos) {
            // Under a pillar it is already lying open.
            if fallen.is_some() {
                return;
            }
            let a = &mut self.actors[i];
            a.cooldown = stats.attack_delay + WHIFF_RECOVERY;
            a.exposed = a.cooldown;
            self.sound_at(Sfx::Swing, end);
            self.float_text(end.as_vec2(), "miss", LIGHTGRAY);
            return;
        }
        // The chain's bite is light; the danger is where it leaves you.
        self.attack_for(i, 0, (1, spec.share));
        let d = (ppos - from).signum();
        self.actors[i].bump = d.as_vec2() * 0.35;
        self.actors[i].cooldown = stats.attack_delay;
        if self.dead {
            return;
        }
        let to = path[0];
        if to != ppos && self.occupant(to).is_none() {
            let p = &mut self.actors[0];
            p.pos = to;
            p.step_speed = KNOCKBACK_SPEED;
            self.stride = None;
            self.on_player_moved();
        }
        let p = &mut self.actors[0];
        p.cooldown = p.cooldown.max(spec.stagger);
        self.log(spec.catch, RED);
    }

    /// The tiles a glob of slag landing on `at` covers: that one, and the four beside
    /// it that aren't wall.
    pub fn slag_tiles(&self, at: IVec2) -> Vec<IVec2> {
        let mut tiles = vec![at];
        tiles.extend(DIRS8[..4].iter().map(|&d| at + d).filter(|&p| self.map.tile(p).walkable()));
        tiles
    }

    /// Monster `i` starts lobbing a glob of slag at the player, if they stand in
    /// view within range but not next to it, and it is ready. The glob is aimed at
    /// the tile the player is on when it is thrown.
    fn start_lob(&mut self, i: usize, lob: &LobSpec) -> bool {
        let (from, at) = (self.actors[i].pos, self.actors[0].pos);
        let range = (at - from).abs().max_element();
        if self.actors[i].lob_ready > 0.0 || !(2..=lob.range).contains(&range) || !self.map.clear_line(from, at) {
            return false;
        }
        let a = &mut self.actors[i];
        a.lob = lob.windup;
        a.lob_at = at;
        a.lob_ready = lob.cooldown;
        if at.x != from.x {
            a.flip = at.x < from.x;
        }
        self.sound_at(lob.throw, from);
        true
    }

    /// A lobbed glob of slag comes down. It splashes the tile it was aimed at and
    /// spatters the four beside it, hitting the player if they are on any of them.
    fn splash(&mut self, i: usize) {
        let Some(lob) = self.actors[i].kind.stats().traits.lob else { return };
        let at = self.actors[i].lob_at;
        self.actors[i].lob = 0.0;
        self.actors[i].cooldown = self.actors[i].kind.stats().attack_delay;
        let tiles = self.slag_tiles(at);
        self.sound_at(lob.impact, at);
        // Sparks and spits of orange, in a fixed pattern so the run's rolls are untouched.
        for (n, &p) in tiles.iter().enumerate() {
            for k in 0..4 {
                let angle = (n * 4 + k) as f32 * 1.7;
                let vel = vec2(angle.cos() * 2.0, angle.sin() * 1.0 - 2.2);
                let color = if k % 2 == 0 { ORANGE } else { Color::new(1.0, 0.85, 0.3, 1.0) };
                self.particles.push(Particle::dot(p.as_vec2() + 0.5, vel, color, 0.5));
            }
        }
        let ppos = self.actors[0].pos;
        if !tiles.contains(&ppos) {
            return;
        }
        let share = if ppos == at { lob.damage } else { lob.spatter };
        self.attack_for(i, 0, share);
        self.shake = self.shake.max(0.2);
        if !self.dead {
            self.log(lob.catch, RED);
        }
    }

    /// Monster `i` starts laying a sac on the free tile beside it nearest the
    /// player, if its brood isn't already large and it is ready.
    fn start_lay(&mut self, i: usize, lay: &LaySpec) -> bool {
        let (from, ppos) = (self.actors[i].pos, self.actors[0].pos);
        if self.actors[i].lay_ready > 0.0 {
            return false;
        }
        let nearby = self
            .actors
            .iter()
            .filter(|a| a.alive && a.kind == lay.sac && (a.pos - from).abs().max_element() <= lay.brood_range)
            .count();
        if nearby >= lay.brood_max {
            return false;
        }
        let spot = DIRS8
            .into_iter()
            .filter(|&d| self.map.can_step(from, d) && self.occupant(from + d).is_none())
            .map(|d| from + d)
            .filter(|&p| self.map.tile(p) == Tile::Floor && !self.items.iter().any(|it| it.pos == p))
            .min_by_key(|&p| (p - ppos).length_squared());
        let Some(at) = spot else { return false };
        let a = &mut self.actors[i];
        a.lay = lay.time;
        a.lay_at = at;
        a.lay_ready = lay.cooldown;
        if at.x != from.x {
            a.flip = at.x < from.x;
        }
        true
    }

    /// The sac is laid, unless something has moved onto its tile since.
    fn lay_sac(&mut self, i: usize) {
        let Some(lay) = self.actors[i].kind.stats().traits.lay else { return };
        let at = self.actors[i].lay_at;
        self.actors[i].lay = 0.0;
        self.actors[i].cooldown = 0.6;
        if self.occupant(at).is_some() {
            self.actors[i].lay_ready = 1.0;
            return;
        }
        let mut sac = Actor::new(lay.sac, at, self.depth);
        sac.cooldown = 0.0;
        self.actors.push(sac);
        self.sound_at(lay.sound, at);
        if self.map.is_visible(at) {
            self.log(lay.laid, ORANGE);
        }
    }

    /// A sac splits and its brood pours out: one onto its tile, the rest into free tiles beside it.
    fn hatch(&mut self, i: usize, hatch: &HatchSpec) {
        let pos = self.actors[i].pos;
        let blood = self.actors[i].kind.blood();
        self.actors[i].alive = false;
        let mut spots = vec![pos];
        let offset = self.rng.range(0, 8) as usize;
        for k in 0..8 {
            let d = DIRS8[(offset + k) % 8];
            let to = pos + d;
            if spots.len() < hatch.count
                && self.map.can_step(pos, d)
                && self.occupant(to).is_none()
                && self.map.tile(to) != Tile::Water
            {
                spots.push(to);
            }
        }
        for &p in &spots {
            let mut young = Actor::new(hatch.brood, p, self.depth);
            young.alert = true;
            young.cooldown = 0.3;
            self.actors.push(young);
        }
        self.sound_at(hatch.sound, pos);
        self.burst(pos.as_vec2(), blood, 10);
        if self.map.is_visible(pos) {
            self.log(hatch.split, ORANGE);
        }
    }

    /// The tiles a cleave from `from` aimed along `d` sweeps: the one it aims at and
    /// its two neighbours around the caster, wherever a blow could reach.
    fn cleave_arc(&self, from: IVec2, d: IVec2) -> Vec<IVec2> {
        // The eight neighbours in order around the compass.
        const RING: [IVec2; 8] = [
            IVec2::new(0, -1),
            IVec2::new(1, -1),
            IVec2::new(1, 0),
            IVec2::new(1, 1),
            IVec2::new(0, 1),
            IVec2::new(-1, 1),
            IVec2::new(-1, 0),
            IVec2::new(-1, -1),
        ];
        let k = RING.iter().position(|&x| x == d).expect("a cleave aims at a neighbouring tile");
        [7, 0, 1]
            .map(|turn| RING[(k + turn) % 8])
            .into_iter()
            .filter(|&d| self.map.can_step(from, d))
            .map(|d| from + d)
            .collect()
    }

    /// Monster `i` heaves its chain back to cleave across the player's side of it,
    /// aimed along `d`.
    fn heave(&mut self, i: usize, d: IVec2) {
        let Some(spec) = self.actors[i].kind.stats().traits.cleave else { return };
        let arc = self.cleave_arc(self.actors[i].pos, d);
        let a = &mut self.actors[i];
        a.cleave = spec.windup;
        a.cleave_arc = arc;
        a.cleave_ready = spec.cooldown;
        if d.x != 0 {
            a.flip = d.x < 0;
        }
        let at = a.pos;
        self.sound_at(spec.sound, at);
        self.events.push(Event::Hint(Hint::WindUp));
    }

    /// A cleave sweeps its arc. It strikes the player hard if they are still in it
    /// and throws them back a pace; otherwise it whiffs, leaving an opening.
    fn sweep(&mut self, i: usize) {
        let arc = std::mem::take(&mut self.actors[i].cleave_arc);
        self.actors[i].cleave = 0.0;
        let (from, ppos) = (self.actors[i].pos, self.actors[0].pos);
        // Links whip across the arc, hit or miss.
        let across = match (arc.first(), arc.last()) {
            (Some(&f), Some(&l)) => (l - f).as_vec2().normalize_or_zero(),
            _ => Vec2::ZERO,
        };
        for &p in &arc {
            let vel = across * 3.0 + (p - from).as_vec2() - vec2(0.0, 0.5);
            self.particles.push(Particle::dot(p.as_vec2() + 0.5, vel, GRAY, 0.35));
        }
        let stats = self.actors[i].kind.stats();
        let Some(spec) = stats.traits.cleave else { return };
        let d = arc.get(arc.len() / 2).map_or(ppos - from, |&p| p - from);
        self.actors[i].bump = d.as_vec2() * 0.45;
        if !arc.contains(&ppos) {
            let a = &mut self.actors[i];
            a.cooldown = stats.attack_delay + WHIFF_RECOVERY;
            a.exposed = a.cooldown;
            self.sound_at(Sfx::Swing, from + d);
            self.float_text((from + d).as_vec2(), "miss", LIGHTGRAY);
            return;
        }
        self.attack_for(i, 0, spec.damage);
        self.actors[i].cooldown = stats.attack_delay;
        self.shake = self.shake.max(0.35);
        if self.dead {
            return;
        }
        let back = (ppos - from).signum();
        let to = ppos + back;
        if self.map.can_step(ppos, back) && self.occupant(to).is_none() && self.npc_at(to).is_none() {
            let p = &mut self.actors[0];
            p.pos = to;
            p.step_speed = KNOCKBACK_SPEED;
            self.stride = None;
            self.on_player_moved();
        }
        let p = &mut self.actors[0];
        p.cooldown = p.cooldown.max(spec.stagger);
        self.log(spec.catch, RED);
    }

    /// Steps monster `i` to the free neighbouring tile furthest from the player,
    /// without spending any of the recovery its attack just started.
    fn flit_away(&mut self, i: usize) {
        let pos = self.actors[i].pos;
        let mut best_v = self.flow[self.map.idx(pos)];
        let mut best = None;
        for d in DIRS8 {
            let to = pos + d;
            if self.map.can_step(pos, d) && self.occupant(to).is_none() && self.map.tile(to) != Tile::Water {
                let v = self.flow[self.map.idx(to)];
                if v > best_v {
                    best_v = v;
                    best = Some(d);
                }
            }
        }
        if let Some(d) = best {
            let a = &mut self.actors[i];
            a.pos += d;
            a.step_speed = d.as_vec2().length() / a.kind.stats().move_delay;
        }
    }

    /// The free neighbouring step that gets closest to the player, if any.
    fn flow_step(&mut self, pos: IVec2) -> Option<IVec2> {
        let mut best_v = self.flow[self.map.idx(pos)];
        let mut best = None;
        let offset = self.rng.range(0, 8) as usize; // Randomize tie-breaking.
        for k in 0..8 {
            let d = DIRS8[(offset + k) % 8];
            if !self.map.can_path(pos, d) || self.occupant(pos + d).is_some() {
                continue;
            }
            let v = self.flow[self.map.idx(pos + d)];
            if v < best_v {
                best_v = v;
                best = Some(d);
            }
        }
        best
    }

    // ---------------------------------------------------------------- effects

    /// Townsfolk and passers-by slide from tile to tile as they walk.
    fn glide_folk(&mut self, dt: f32) {
        let glide = |draw: &mut Vec2, stride: &mut f32, pos: IVec2| {
            let delta = pos.as_vec2() - *draw;
            let step = dt * 4.0;
            let before = *draw;
            *draw = if delta.length() <= step { pos.as_vec2() } else { *draw + delta.normalize() * step };
            walk(stride, before, *draw, pos);
        };
        for n in &mut self.npcs {
            glide(&mut n.draw, &mut n.stride, n.pos);
        }
        for w in &mut self.walkers {
            glide(&mut w.draw, &mut w.stride, w.pos);
        }
    }

    fn update_effects(&mut self, dt: f32) {
        for a in &mut self.actors {
            // Glide at the step's own pace, a touch faster to absorb frame jitter.
            let speed = a.step_speed * 1.05;
            let delta = a.pos.as_vec2() - a.draw;
            let dist = delta.length();
            let before = a.draw;
            if dist > 3.0 || dist <= speed * dt {
                a.draw = a.pos.as_vec2();
            } else {
                a.draw += delta / dist * speed * dt;
            }
            walk(&mut a.stride, before, a.draw, a.pos);
            a.bump *= (1.0 - dt * 14.0).max(0.0);
            a.squash *= (1.0 - dt * 9.0).max(0.0);
            a.flash = (a.flash - dt).max(0.0);
            a.exposed = (a.exposed - dt).max(0.0);
            a.reeling = (a.reeling - dt).max(0.0);
            if a.exposed == 0.0 {
                a.punished = false;
            }
            a.slowed = (a.slowed - dt).max(0.0);
        }
        self.flare_glow = (self.flare_glow - dt).max(0.0);

        self.glide_folk(dt);

        let follow = 1.0 - (-dt * 10.0).exp();
        self.camera += (self.actors[0].draw - self.camera) * follow;
        self.shake = (self.shake - dt).max(0.0);

        for t in &mut self.texts {
            t.age += dt;
            t.pos.y -= dt * TEXT_RISE;
        }
        self.texts.retain(|t| t.age < TEXT_LIFE);

        for p in &mut self.particles {
            p.pos += p.vel * dt;
            p.vel *= (1.0 - dt * p.drag).max(0.0);
            p.life -= dt;
        }
        self.particles.retain(|p| p.life > 0.0);
        for g in &mut self.ghosts {
            g.life -= dt;
        }
        self.ghosts.retain(|g| g.life > 0.0);

        for m in &mut self.messages {
            m.age += dt;
        }
    }

    /// Where this level's closet `n` is kept in `closet_fights`.
    fn closet_key(&self, n: usize) -> i32 {
        self.depth * 1000 + n as i32
    }

    /// Notes how many blows the player had taken when a fight with monster `i`'s
    /// closet pack began, if it belongs to one and the fight hasn't begun already.
    fn begin_closet_fight(&mut self, i: usize) {
        if let Some(n) = self.actors[i].closet {
            let key = self.closet_key(n);
            self.closet_fights.entry(key).or_insert(self.hits_taken);
        }
    }

    /// Monster `t` has fallen: if it was the last of a closet's pack and the player
    /// took no blow through the whole fight, that's a feat.
    fn finish_closet_fight(&mut self, t: usize) {
        let Some(n) = self.actors[t].closet else { return };
        let others = self.actors.iter().any(|a| a.alive && a.closet == Some(n));
        if !others && self.closet_fights.get(&self.closet_key(n)) == Some(&self.hits_taken) {
            self.events.push(Event::Feat(Feat::CleanDoorway));
        }
    }

    /// Puts a first-time hint up, in the log as well so it can be read again.
    pub fn show_hint(&mut self, text: &str) {
        self.toast = Some(Toast { title: None, text: text.to_string(), at: self.time });
        self.log(text, SKYBLUE);
    }

    /// Announces a feat just earned.
    pub fn show_feat(&mut self, feat: Feat) {
        let (name, how) = lore::feat_text(feat);
        self.toast = Some(Toast { title: Some(lore::FEAT_EARNED), text: format!("{name}: {how}"), at: self.time });
        self.log(format!("Feat earned: {name}."), GOLD);
    }

    fn log(&mut self, text: impl Into<String>, color: Color) {
        self.messages.push(Message { text: text.into(), color, age: 0.0 });
        if self.messages.len() > MAX_MESSAGES {
            self.messages.remove(0);
        }
    }

    fn float_text(&mut self, at: Vec2, text: impl Into<String>, color: Color) {
        let pos = at + vec2(0.5, 0.0);
        // The lowest line that no word still crowding this spot is already on.
        let taken = |lane: u8| {
            self.texts.iter().any(|t| {
                t.lane == lane
                    && t.age < TEXT_LANE_HOLD
                    && (t.pos.x - pos.x).abs() < TEXT_LANE_REACH
                    && (t.pos.y + t.age * TEXT_RISE - pos.y).abs() < TEXT_LANE_REACH
            })
        };
        let lane = (0..TEXT_LANES).find(|&l| !taken(l)).unwrap_or(0);
        self.texts.push(FloatText { pos, text: text.into(), color, age: 0.0, lane });
    }

    fn burst(&mut self, at: Vec2, color: Color, n: usize) {
        for _ in 0..n {
            let angle = self.rng.f32() * std::f32::consts::TAU;
            let speed = 1.5 + self.rng.f32() * 3.5;
            let life = 0.3 + self.rng.f32() * 0.4;
            self.particles.push(Particle::dot(
                at + vec2(0.5, 0.5),
                vec2(angle.cos(), angle.sin()) * speed,
                color,
                life,
            ));
        }
    }

    /// What flies from a creature as it dies, on top of the burst of its blood: its
    /// `gore` sprays (see `content::monsters`). It rolls on `fx`, so it never
    /// changes the run.
    fn death_flair(&mut self, at: Vec2, kind: Kind) {
        for &Spray { count, bit, colors, speed: (lo, hi), life, size, drag } in kind.stats().gore {
            for _ in 0..count {
                let angle = self.fx.f32() * std::f32::consts::TAU;
                let speed = lo + self.fx.f32() * (hi - lo);
                let color = colors[self.fx.range(0, colors.len() as i32) as usize];
                let life = life * (0.7 + self.fx.f32() * 0.6);
                self.particles.push(Particle {
                    pos: at + vec2(0.5, 0.5),
                    vel: vec2(angle.cos(), angle.sin()) * speed,
                    color,
                    life,
                    span: life,
                    bit,
                    size,
                    drag,
                });
            }
        }
    }
}

/// The Warden's chain and cleave, for tests that dodge or time them.
#[cfg(test)]
fn warden_chain() -> crate::content::monsters::ChainSpec {
    Kind::Warden.stats().traits.chain.expect("the Warden casts a chain")
}

/// The deep monsters' abilities, likewise.
#[cfg(test)]
fn lob() -> LobSpec {
    Kind::Slagspitter.stats().traits.lob.expect("the slagspitter lobs")
}

#[cfg(test)]
fn lay() -> LaySpec {
    Kind::HollowMother.stats().traits.lay.expect("the hollow-mother lays")
}

#[cfg(test)]
fn hatch() -> HatchSpec {
    Kind::EggSac.stats().traits.hatch.expect("an egg-sac hatches")
}

#[cfg(test)]
fn eel_shock() -> ShockSpec {
    Kind::Eel.stats().traits.shock.expect("the eel shocks")
}

#[cfg(test)]
fn warden_cleave() -> crate::content::monsters::CleaveSpec {
    Kind::Warden.stats().traits.cleave.expect("the Warden cleaves")
}

#[path = "clapper.rs"]
mod clapper;
pub use clapper::{Clapper, WELL_DEPTH};
#[path = "duty.rs"]
mod duty;
pub use duty::{Charge, Sluice};
#[path = "packs.rs"]
mod packs;
pub use packs::{Part, Role};

#[cfg(test)]
#[path = "balance.rs"]
mod balance_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::town::{BELFRY, TOWN};
    use crate::map::Haunt;

    const DT: f32 = 1.0 / 60.0;

    fn assert_invariants(g: &Game) {
        assert_eq!(g.actors[0].kind, Kind::Player);
        for (i, n) in g.npcs.iter().enumerate() {
            assert!(g.map.tile(n.pos).walkable(), "{} inside a wall", n.person().name);
            assert!(g.occupant(n.pos).is_none(), "{} shares a tile with an actor", n.person().name);
            assert!(g.npcs[i + 1..].iter().all(|o| o.pos != n.pos), "townsfolk share a tile");
            assert!((n.pos - n.home).abs().max_element() <= 1, "{} strayed from home", n.person().name);
        }
        for (i, w) in g.walkers.iter().enumerate() {
            assert!(g.map.tile(w.pos).walkable(), "a passer-by inside a wall at {}", w.pos);
            assert!(g.npc_at(w.pos).is_none(), "a passer-by on a townsperson at {}", w.pos);
            assert!(g.walkers[i + 1..].iter().all(|o| o.pos != w.pos), "passers-by share a tile");
        }
        let alive: Vec<&Actor> = g.actors.iter().filter(|a| a.alive).collect();
        for (i, a) in alive.iter().enumerate() {
            assert!(g.map.tile(a.pos).walkable(), "{:?} inside a wall at {:?}", a.kind, a.pos);
            for b in &alive[i + 1..] {
                assert_ne!(a.pos, b.pos, "{:?} and {:?} share a tile", a.kind, b.kind);
            }
        }
    }

    /// Game with only the player, plus one monster `steps` tiles away along open floor.
    fn duel(kind: Kind, steps: i32) -> Game {
        let mut g = Game::new(11);
        g.descend();
        g.arrive(g.map.rope);
        g.actors.truncate(1);
        let p = g.actors[0].pos;
        let dist = g.map.distances(p);
        let i = (0..dist.len())
            .find(|&i| dist[i] == steps && g.map.visible[i] && g.map.tiles[i] == Tile::Floor)
            .expect("a visible tile at that distance");
        g.actors.push(Actor::new(kind, g.map.pos(i), 1));
        g
    }

    #[test]
    fn the_music_hears_what_threatens() {
        let mut g = duel(Kind::Rat, 2);
        g.actors[1].alert = false;
        assert_eq!(g.mood().tension, Tension::Wary);
        g.actors[1].alert = true;
        assert_eq!(g.mood().tension, Tension::Fight);
        g.actors[1].kind = QUEST.boss.monster;
        assert_eq!(g.mood().tension, Tension::Boss);
        g.actors[1].alive = false;
        let mood = g.mood();
        assert_eq!((mood.tension, mood.hurt, mood.dead), (Tension::Calm, false, false));
        assert_eq!(mood.score, g.map.theme.def().score);
        g.actors[0].hp = 1;
        assert!(g.mood().hurt);
    }

    #[test]
    fn a_run_starts_from_its_class_template() {
        let c = class::DEFAULT;
        let g = Game::new(4);
        let p = g.player();
        assert_eq!((p.hp, p.max_hp, p.atk), (c.start.hp, c.start.hp, c.start.atk));
        assert_eq!(
            (g.gold, g.potions, g.weapon, g.armor),
            (c.start.gold, c.start.potions, c.start.weapon, c.start.armor)
        );
        assert_eq!(g.class().id, c.id);
        // Restarting keeps the class, and a saved run remembers it.
        let mut g = crate::save::from_json(&crate::save::to_json(&g)).expect("loads");
        g.restart();
        assert_eq!(g.class().id, c.id);
        g.restart_with(c, Setup::default());
        assert_eq!(g.player().max_hp, c.start.hp);
    }

    #[test]
    fn walking_strides_on_alternate_legs_and_stands_at_rest() {
        let mut g = duel(Kind::Slime, 4);
        g.actors.truncate(1);
        let p = g.actors[0].pos;
        let dir =
            DIRS8.into_iter().find(|&d| (1..=2).all(|k| g.map.can_step(p + d * (k - 1), d))).expect("room to walk");
        assert_eq!(stride_frame(g.actors[0].stride, g.actors[0].draw, g.actors[0].pos), None);
        let mut seen = Vec::new();
        for _ in 0..200 {
            let me = &g.actors[0];
            if let Some(f) = stride_frame(me.stride, me.draw, me.pos)
                && seen.last() != Some(&f)
            {
                seen.push(f);
            }
            let held = if (me.pos - p).abs().max_element() < 2 { dir } else { IVec2::ZERO };
            g.update(DT, &Input { dir: held, ..Default::default() });
        }
        assert_eq!(seen, vec![0, 1], "one stride per step, on alternate legs");
        let me = &g.actors[0];
        assert_eq!(me.stride, 2.0, "two steps walked, diagonal or not");
        assert_eq!(stride_frame(me.stride, me.draw, me.pos), None, "stands still once arrived");
    }

    #[test]
    fn bumping_a_monster_attacks_without_moving() {
        let mut g = duel(Kind::Slime, 1);
        g.actors[1].cooldown = 100.0; // Keep it passive.
        (g.actors[1].hp, g.actors[1].max_hp) = (1000, 1000); // And alive after the blow.
        let start = g.actors[0].pos;
        let dir = g.actors[1].pos - start;
        g.update(DT, &Input { dir, ..Default::default() });
        assert!(g.actors[1].hp < g.actors[1].max_hp);
        assert_eq!(g.actors[0].pos, start);
    }

    /// Puts the duel's monster next to the player in a direction with open floor
    /// behind it, so it has room to be knocked back. Returns that direction.
    fn line_up(g: &mut Game) -> IVec2 {
        let p = g.actors[0].pos;
        let d = DIRS8
            .into_iter()
            .find(|&d| g.map.can_step(p, d) && g.map.can_step(p + d, d))
            .expect("two open tiles in a row");
        g.actors[1].pos = p + d;
        g.actors[1].draw = (p + d).as_vec2();
        d
    }

    #[test]
    fn monsters_wind_up_before_they_strike() {
        let mut g = duel(Kind::Goblin, 1);
        g.actors[1].alert = true;
        g.actors[1].cooldown = 0.0;
        g.update(DT, &Input::default());
        assert!(g.actors[1].windup > 0.0, "adjacent goblin should start a wind-up");
        assert_eq!(g.actors[0].hp, g.actors[0].max_hp, "no damage before the wind-up ends");

        // Standing still, the blow lands once the wind-up runs out.
        for _ in 0..(Kind::Goblin.stats().windup / DT) as usize + 2 {
            g.update(DT, &Input::default());
        }
        assert!(g.actors[0].hp < g.actors[0].max_hp, "the wound-up blow should land");
    }

    #[test]
    fn a_second_potion_waits_until_the_first_has_settled() {
        let mut g = duel(Kind::Slime, 2);
        g.actors.truncate(1);
        g.potions = 3;
        g.actors[0].max_hp = 100;
        g.actors[0].hp = 1;
        let drink = |g: &mut Game| {
            g.update(DT, &Input { quaff: true, ..Default::default() });
            for _ in 0..(DRINK_TIME / DT) as usize + 2 {
                g.update(DT, &Input::default());
            }
        };
        drink(&mut g);
        assert_eq!(
            (g.actors[0].hp, g.potions),
            (1 + POTION_HEAL_CAP, 2),
            "40% of 100 is over the cap, so it heals the cap"
        );
        drink(&mut g);
        assert_eq!(
            (g.actors[0].hp, g.potions),
            (1 + POTION_HEAL_CAP, 2),
            "the next, straight after, is refused and kept"
        );
        assert!(g.drinking <= 0.0);
        // Wait out the queasiness and it goes down.
        for _ in 0..(QUEASY_TIME / DT) as usize {
            g.update(DT, &Input::default());
        }
        assert_eq!(g.queasy, 0.0);
        drink(&mut g);
        assert_eq!((g.actors[0].hp, g.potions), (1 + 2 * POTION_HEAL_CAP, 1));
    }

    #[test]
    fn drinking_a_potion_takes_a_second_and_leaves_you_helpless() {
        let mut g = duel(Kind::Slime, 2);
        g.actors.truncate(1);
        g.potions = 2;
        g.actors[0].hp = 5;
        let p = g.actors[0].pos;
        let dir = DIRS8
            .into_iter()
            .find(|&d| g.map.can_step(p, d) && g.occupant(p + d).is_none())
            .expect("somewhere to step");
        g.update(DT, &Input { quaff: true, ..Default::default() });
        assert_eq!(g.potions, 1, "the potion is spent when drinking starts");
        assert_eq!(g.actors[0].hp, 5, "it doesn't heal until it's down");

        // Mid-drink, moving, drinking again and taking the stairs all do nothing.
        let busy = Input { dir, quaff: true, descend: true, ..Default::default() };
        for _ in 0..(DRINK_TIME / DT) as usize - 3 {
            g.update(DT, &busy);
        }
        assert_eq!(g.actors[0].pos, p, "can't move while drinking");
        assert_eq!(g.potions, 1, "can't start another potion");
        assert_eq!(g.actors[0].hp, 5);
        assert!(g.drink_progress().is_some_and(|t| t > 0.9));

        for _ in 0..6 {
            g.update(DT, &Input::default());
        }
        assert!(g.drink_progress().is_none());
        assert!(g.actors[0].hp > 5, "the potion heals once it's down");
        g.update(DT, &Input { dir, ..Default::default() });
        assert_ne!(g.actors[0].pos, p, "free to move again");
    }

    #[test]
    fn stepping_off_the_target_tile_dodges() {
        let mut g = duel(Kind::Skeleton, 1);
        g.actors[1].alert = true;
        g.actors[1].cooldown = 0.0;
        g.update(DT, &Input::default());
        let (p, aim) = (g.actors[0].pos, g.actors[1].windup_dir);
        assert_eq!(g.actors[1].pos + aim, p, "the wind-up aims at the player");

        let away = DIRS8
            .into_iter()
            .find(|&d| g.map.can_step(p, d) && g.occupant(p + d).is_none())
            .expect("somewhere to step");
        g.update(DT, &Input { dir: away, ..Default::default() });
        assert_ne!(g.actors[0].pos, p, "the player stepped aside");
        for _ in 0..(Kind::Skeleton.stats().windup / DT) as usize + 2 {
            g.update(DT, &Input::default());
        }
        assert_eq!(g.actors[0].hp, g.actors[0].max_hp, "a dodged blow does no damage");
        assert!(g.texts.iter().any(|t| t.text == "miss"));
        assert!(g.actors[1].cooldown > 0.5, "a whiff leaves the monster recovering");
    }

    #[test]
    fn punishing_a_whiff_knocks_the_monster_back() {
        let mut g = duel(Kind::Slime, 1);
        let d = line_up(&mut g);
        let p = g.actors[0].pos;
        g.actors[1].hp = 1000;

        // Ordinary hits on a monster that hasn't swung leave it in place; only crits shove.
        g.actors[1].cooldown = 100.0;
        for _ in 0..5 {
            g.actors[1].pos = p + d;
            g.attack(0, 1);
            let crit = g.texts.last().is_some_and(|t| t.text.ends_with('!'));
            assert_eq!(g.actors[1].pos == p + d, !crit, "only crits shove a monster that hasn't swung");
        }
        g.actors[1].pos = p + d;

        // Make it whiff, as if the player had dodged: its blow lands on an empty tile.
        g.actors[1].alert = true;
        g.actors[1].cooldown = 0.0;
        g.actors[1].windup = DT / 2.0;
        g.actors[1].windup_dir = d;
        g.update(DT, &Input::default());
        assert!(g.texts.iter().any(|t| t.text == "miss"));
        assert!(g.actors[1].exposed > 0.0, "a whiff leaves the monster exposed");

        // Hitting it now (even mid wind-up) shoves it back a tile and staggers it.
        g.actors[0].cooldown = 0.0;
        g.actors[1].windup = 0.3;
        g.actors[1].windup_dir = -d;
        g.update(DT, &Input { dir: d, ..Default::default() });
        let slime = &g.actors[1];
        assert_eq!(slime.pos, p + d * 2, "the hit shoves the slime back a tile");
        assert_eq!(slime.windup, 0.0, "the shove breaks its wind-up");
        assert!(slime.cooldown >= KNOCKBACK_STAGGER - DT, "and staggers it");
        assert_eq!(slime.exposed, 0.0, "one shove per opening");
    }

    #[test]
    fn knockback_needs_room() {
        let mut g = duel(Kind::Rat, 1);
        g.actors[1].hp = 1000;
        g.actors[1].exposed = 10.0;
        let p = g.actors[0].pos;
        // Find a direction whose next tile is open but the one beyond is not.
        let Some(d) = DIRS8.into_iter().find(|&d| g.map.can_step(p, d) && !g.map.can_step(p + d, d)) else {
            return;
        };
        g.actors[1].pos = p + d;
        g.attack(0, 1);
        assert_eq!(g.actors[1].pos, p + d, "no room to be shoved into");
    }

    #[test]
    fn monsters_notice_chase_and_attack() {
        let mut g = duel(Kind::Goblin, 4);
        for _ in 0..(5.0 / DT) as usize {
            g.update(DT, &Input::default());
        }
        assert!(g.actors[1].alert);
        assert!(g.actors[0].hp < g.actors[0].max_hp, "goblin never landed a hit");
    }

    #[test]
    fn diagonal_steps_are_no_faster_than_straight_ones() {
        let mut g = Game::new(3);
        // Open cobbles in town with room to step right, down, and diagonally.
        let open = |g: &Game, p: IVec2| g.map.tile(p) == Tile::Floor && g.npc_at(p).is_none();
        let start = (0..g.map.tiles.len())
            .map(|i| g.map.pos(i))
            .find(|&p| [ivec2(0, 0), ivec2(1, 0), ivec2(0, 1), ivec2(1, 1)].iter().all(|&d| open(&g, p + d)))
            .expect("a 2x2 patch of open floor");

        let mut speed = |d: IVec2| {
            g.actors[0].pos = start;
            assert!(g.try_act(0, d));
            d.as_vec2().length() / g.actors[0].cooldown
        };
        let (straight, diagonal) = (speed(ivec2(1, 0)), speed(ivec2(1, 1)));
        assert!((straight - diagonal).abs() < 1e-4, "straight {straight} vs diagonal {diagonal} tiles/s");
    }

    #[test]
    fn diagonal_walking_keeps_the_footstep_beat() {
        let mut g = Game::new(11);
        g.descend();
        g.actors.truncate(1);
        g.items.clear();
        let start = ivec2(5, 5);
        for y in 4..20 {
            for x in 4..20 {
                g.map.set(ivec2(x, y), Tile::Floor);
            }
        }
        // Walks one way for 1.3 seconds, then stands still for as long, and
        // returns the footfalls heard while walking.
        let mut walk = |d: IVec2| {
            g.actors[0].pos = start;
            g.actors[0].cooldown = 0.0;
            g.stride = None;
            let mut heard = 0;
            for frame in 0..156 {
                g.sounds.clear();
                let dir = if frame < 78 { d } else { IVec2::ZERO };
                g.update(DT, &Input { dir, ..Default::default() });
                let n = g.sounds.iter().filter(|&&(s, _)| s == Sfx::Step).count();
                assert!(n <= 1, "footfalls bunched up walking {d}");
                assert!(frame < 78 + 8 || n == 0, "footfall while standing still");
                heard += n;
            }
            heard
        };
        let (straight, diagonal) = (walk(ivec2(1, 0)), walk(ivec2(1, 1)));
        assert_eq!(straight, 10);
        assert!(diagonal.abs_diff(straight) <= 1, "straight {straight} vs diagonal {diagonal} footfalls");
    }

    #[test]
    fn game_events_request_sounds() {
        let heard = |g: &Game, sfx: Sfx| g.sounds.iter().any(|&(s, _)| s == sfx);
        let mut g = duel(Kind::Rat, 1);
        g.sounds.clear();
        g.actors[1].hp = 1;
        g.actors[1].cooldown = 100.0;
        let dir = g.actors[1].pos - g.actors[0].pos;
        g.update(DT, &Input { dir, ..Default::default() });
        assert!(heard(&g, Sfx::Swing) && heard(&g, Sfx::RatDeath));
        assert!(heard(&g, Sfx::Hit) || heard(&g, Sfx::Crit));

        g.climb_rope();
        assert!(heard(&g, Sfx::Rope));
        assert_eq!(g.ambience()[0], (Ambience::Town, 1.0));
        g.sounds.clear();
        assert!(g.buy(Ware::Gear(2)).is_err());
        assert!(heard(&g, Sfx::Denied));
        assert!(g.buy(Ware::Potion).is_ok());
        assert!(heard(&g, Sfx::Purchase));
    }

    #[test]
    fn each_kind_of_place_has_its_own_ambience_with_layers_nearby() {
        let mut g = Game::new(7);
        let mut beds = Vec::new();
        for _ in 0..=8 {
            let (bed, gain) = g.ambience()[0];
            assert_eq!(gain, 1.0);
            if beds.last() != Some(&bed) {
                beds.push(bed);
            }
            g.descend();
        }
        use Ambience::*;
        assert_eq!(beds, [Town, Undercroft, Crypt, Ossuary, Caverns, DrownedCaves, BlackHollows]);
        assert!(beds.iter().all(|b| b.is_bed()));

        let gain = |g: &Game, amb: Ambience| g.ambience().iter().find(|a| a.0 == amb).map_or(0.0, |a| a.1);
        let mut g = Game::new(7);
        g.descend();
        g.descend();
        let me = g.actors[0].pos;
        for t in g.map.tiles.iter_mut().filter(|t| **t == Tile::Water) {
            *t = Tile::Floor;
        }
        g.map.decor.fill(map::Decor::None);
        assert_eq!(g.ambience().len(), 1, "nothing nearby, so only the bed");
        g.map.set(me + ivec2(0, 3), Tile::Water);
        g.refresh_view();
        let far = gain(&g, Water);
        g.map.set(me + ivec2(1, 0), Tile::Water);
        g.refresh_view();
        assert!(0.0 < far && far < gain(&g, Water), "water is louder up close");
        let i = g.map.idx(me);
        g.map.decor[i] = map::Decor::Candles;
        assert_eq!(gain(&g, Candles), 1.0);

        let mut g = Game::new(7);
        g.meet_boss();
        assert_eq!(gain(&g, WardenHall), 1.0, "the Warden's hall has its own sound");
        assert_eq!(g.ambience()[0].0, Ossuary);
        for a in g.actors.iter_mut().filter(|a| a.kind == Kind::Warden) {
            a.alive = false;
        }
        assert_eq!(gain(&g, WardenHall), 0.0, "and falls quiet once the Warden is laid to rest");
    }

    /// A game on the first level with the player standing beside its first
    /// brazier and no monsters about.
    fn by_a_brazier(seed: u64) -> (Game, IVec2) {
        let mut g = Game::new(seed);
        g.peek_at_brazier(false, false);
        g.actors.truncate(1);
        let b = g.map.braziers[0];
        assert_eq!(g.map.cold_brazier_near(g.actors[0].pos), Some(b), "the player stands beside it");
        (g, b)
    }

    const USE: Input =
        Input { dir: IVec2::ZERO, quaff: false, flare: false, descend: true, restart: false, pick: None };

    fn idle(g: &mut Game, secs: f32) {
        for _ in 0..(secs / DT).round() as i32 {
            g.update(DT, &Input::default());
        }
    }

    #[test]
    fn kneeling_for_a_second_lights_a_brazier_that_stays_lit() {
        let (mut g, b) = by_a_brazier(5);
        let n = g.map.braziers.len();
        g.update(DT, &USE);
        assert!(g.kneel_progress().is_some(), "pressing Use begins the kneel");
        assert_eq!(g.map.decor(b), map::Decor::BrazierCold, "not yet");
        idle(&mut g, KNEEL_TIME * 0.5);
        assert!(g.kneel_progress().is_some_and(|t| (0.3..0.8).contains(&t)));
        assert_eq!(g.map.decor(b), map::Decor::BrazierCold);
        idle(&mut g, KNEEL_TIME * 0.6);
        assert_eq!(g.map.decor(b), map::Decor::BrazierLit);
        assert!(g.kneel_progress().is_none());
        assert!(g.sounds.iter().any(|&(s, _)| s == Sfx::BrazierLight));
        assert_eq!(g.map.braziers_lit(), (1, n));
        // Walking into a brazier doesn't move you, lit or cold.
        let at = g.actors[0].pos;
        let toward = (b - at).signum();
        idle(&mut g, 0.5);
        g.update(DT, &Input { dir: toward, ..Default::default() });
        assert_eq!(g.actors[0].pos, at);
        assert_invariants(&g);
    }

    #[test]
    fn a_blow_breaks_the_kneel_and_walking_off_abandons_it() {
        let (mut g, b) = by_a_brazier(5);
        g.update(DT, &USE);
        idle(&mut g, 0.3);
        assert!(g.kneel_progress().is_some());
        // A monster's blow lands: the kneel breaks and the brazier stays cold.
        let me = g.actors[0].pos;
        let free = DIRS8.into_iter().map(|d| me + d).find(|&p| g.map.tile(p).walkable()).unwrap();
        g.actors.push(Actor::new(Kind::Rat, free, 1));
        g.attack(1, 0);
        assert!(g.kneel_progress().is_none(), "the hit broke the kneel");
        idle(&mut g, KNEEL_TIME * 2.0);
        assert_eq!(g.map.decor(b), map::Decor::BrazierCold);
        assert!(g.messages.iter().any(|m| m.text.contains("breaks your kneel")));
        // Walking away mid-kneel abandons it too.
        g.actors.truncate(1);
        g.actors[0].cooldown = 0.0;
        g.update(DT, &USE);
        assert!(g.kneel_progress().is_some());
        let away = DIRS8.into_iter().find(|&d| g.map.can_step(me, d) && me + d != b).unwrap();
        g.update(DT, &Input { dir: away, ..Default::default() });
        assert!(g.kneel_progress().is_none());
        idle(&mut g, KNEEL_TIME * 2.0);
        assert_eq!(g.map.decor(b), map::Decor::BrazierCold);
    }

    #[test]
    fn lit_braziers_are_kept_with_the_level_and_the_save() {
        let (mut g, b) = by_a_brazier(8);
        g.update(DT, &USE);
        idle(&mut g, KNEEL_TIME + 0.2);
        assert_eq!(g.map.decor(b), map::Decor::BrazierLit);
        let depth = g.depth;
        g.climb_rope();
        g.enter_level(depth, Arrival::Ladder);
        assert_eq!(g.map.decor(b), map::Decor::BrazierLit, "still lit on the way back");
        let loaded = crate::save::from_json(&crate::save::to_json(&g)).expect("loads");
        assert_eq!(loaded.map.decor(b), map::Decor::BrazierLit, "and after a save");
        assert_eq!(loaded.map.braziers, g.map.braziers);
    }

    #[test]
    fn the_last_brazier_shows_the_stair_and_heals() {
        let (mut g, _) = by_a_brazier(5);
        let (exit, hp) = (g.map.exit, 10);
        // Forget the stair, so that lighting the last brazier has something to show.
        for d in DIRS8.into_iter().chain([IVec2::ZERO]) {
            let i = g.map.idx(exit + d);
            g.map.explored[i] = false;
        }
        g.actors[0].hp = hp;
        let all = g.map.braziers.clone();
        for &b in &all[1..] {
            g.map.set_decor(b, map::Decor::BrazierLit);
        }
        assert!(!g.map.explored[g.map.idx(exit)]);
        g.update(DT, &USE);
        idle(&mut g, KNEEL_TIME + 0.2);
        assert_eq!(g.map.braziers_lit(), (all.len(), all.len()));
        assert!(g.map.explored[g.map.idx(exit)], "the way down shows itself");
        let heal = g.actors[0].hp - hp;
        assert!(heal >= 4 && heal <= g.actors[0].max_hp / 4, "a small heal, not a potion's: {heal}");
        // Lighting an earlier one gave nothing of the kind.
        let (mut g, _) = by_a_brazier(5);
        g.actors[0].hp = hp;
        g.update(DT, &USE);
        idle(&mut g, KNEEL_TIME + 0.2);
        assert_eq!(g.actors[0].hp, hp);
    }

    #[test]
    fn skeletons_in_brazier_light_take_one_more_from_every_blow() {
        let (mut g, b) = by_a_brazier(5);
        let me = g.actors[0].pos;
        // A spot beside the player, in the brazier's sight and reach.
        let spot = DIRS8.into_iter().map(|d| me + d).find(|&p| g.map.tile(p).walkable() && p != b).unwrap();
        let damage = |g: &mut Game, kind: Kind| {
            let mut dealt = Vec::new();
            for _ in 0..40 {
                g.actors.truncate(1);
                g.actors.push(Actor::new(kind, spot, 1));
                g.actors[1].hp = 1000;
                g.actors[0].atk = (4, 4);
                g.attack(0, 1);
                dealt.push(1000 - g.actors[1].hp);
            }
            dealt
        };
        let cold = damage(&mut g, Kind::Skeleton);
        g.map.set_decor(b, map::Decor::BrazierLit);
        assert!(g.map.brazier_light(spot));
        let lit = damage(&mut g, Kind::Skeleton);
        assert!(cold.iter().all(|&d| d == 4 || d == 8), "a cold skeleton takes plain damage: {cold:?}");
        assert!(lit.iter().all(|&d| d == 5 || d == 9), "+1 a blow in the light: {lit:?}");
        // Nothing else in the light takes the bonus.
        let rats = damage(&mut g, Kind::Rat);
        assert!(rats.iter().all(|&d| d == 4 || d == 8), "a rat takes plain damage: {rats:?}");
    }

    /// The Black Hollows with the player beside an ember crack and nobody else about.
    fn by_a_crack() -> (Game, IVec2) {
        let mut g = Game::new(9);
        g.peek_at_embers();
        g.actors.truncate(1);
        let crack = (0..g.map.tiles.len())
            .map(|i| g.map.pos(i))
            .filter(|&p| g.map.decor(p) == map::Decor::Embers)
            .min_by_key(|&p| (p - g.actors[0].pos).length_squared())
            .expect("a crack");
        (g, crack)
    }

    /// Seconds from now until the crack at `p` is `phase`.
    fn until(g: &Game, p: IVec2, phase: impl Fn(map::Ember) -> bool) -> f32 {
        (0..2000).map(|k| k as f32 * 0.01).find(|&dt| phase(map::ember_phase(p, g.time + dt))).expect("it comes round")
    }

    /// A monster shoved onto a crack that is flaring is burned, as one that steps on it is.
    #[test]
    fn a_shove_onto_a_flaring_crack_burns() {
        let (mut g, crack) = by_a_crack();
        let (from, d) = DIRS8
            .into_iter()
            .map(|d| (crack - d, d))
            .find(|&(p, d)| g.map.open(p) && g.map.can_step(p, d) && g.map.decor(p) != map::Decor::Embers)
            .expect("a way onto the crack");
        g.time += until(&g, crack, |e| e == map::Ember::Flaring) + 0.05;
        g.actors.push(Actor::new(Kind::Rat, from, 8));
        g.actors[1].hp = 100;
        g.knock_back(1, d, KNOCKBACK_STAGGER);
        assert_eq!(g.actors[1].pos, crack, "shoved onto the crack");
        assert_eq!(100 - g.actors[1].hp, EMBER_DAMAGE + (g.depth - 8).max(0) / 2);
    }

    #[test]
    fn ember_cracks_burn_whoever_stands_on_them_as_they_flare() {
        let (mut g, crack) = by_a_crack();
        let hp = g.actors[0].hp;
        // Standing off the crack, nothing happens, flare after flare.
        idle(&mut g, map::EMBER_PERIOD * 2.0);
        assert_eq!(g.actors[0].hp, hp);
        // A rat stands on it through a whole cycle and burns once.
        let me = g.actors[0].pos;
        let rat_at = crack;
        g.actors.push(Actor::new(Kind::Rat, rat_at, 8));
        g.actors[1].hp = 100;
        g.actors[1].cooldown = 1000.0;
        g.sounds.clear();
        idle(&mut g, map::EMBER_PERIOD + 0.1);
        let burn = EMBER_DAMAGE + (g.depth - 8).max(0) / 2;
        assert_eq!(100 - g.actors[1].hp, burn, "one burn a flare");
        assert!(g.actors[1].alive);
        // The player standing on one is burned too, and a kneel is broken by it.
        g.actors.truncate(1);
        let player = &mut g.actors[0];
        player.pos = crack;
        player.draw = crack.as_vec2();
        g.kneeling = Some((g.map.braziers.first().copied().unwrap_or(me), 5.0));
        idle(&mut g, map::EMBER_PERIOD + 0.1);
        assert_eq!(hp - g.actors[0].hp, burn);
        assert!(g.kneeling.is_none());
        assert!(g.sounds.iter().any(|&(s, _)| s == Sfx::EmberFlare), "the flare is heard");
    }

    /// Dying on a crack is recorded as the crack's doing, and a creature's blow after
    /// that takes the blame back.
    #[test]
    fn a_death_in_the_cracks_is_told_so_in_the_history() {
        let (mut g, crack) = by_a_crack();
        let player = &mut g.actors[0];
        player.pos = crack;
        player.draw = crack.as_vec2();
        player.hp = 1;
        idle(&mut g, map::EMBER_PERIOD + 0.1);
        assert!(g.dead);
        assert_eq!(g.run_record(0).cause(), format!("Slain by an ember crack on depth {}", g.depth));

        let (mut g, _) = by_a_crack();
        g.scorched = true;
        g.actors.push(Actor::new(Kind::Rat, g.actors[0].pos + ivec2(1, 0), 8));
        g.attack(1, 0);
        assert_eq!(g.run_record(0).killer.as_deref(), Some("a rat"));
    }

    /// A daily descent's braziers and cracks come from the day alone, like the rest of the level.
    #[test]
    fn a_daily_descents_braziers_and_cracks_are_the_same_for_everyone() {
        let day = 20_731;
        let seen = |seed: u64, spin: usize| {
            let mut g = Game::new(seed);
            g.restart_with(class::DEFAULT, Setup { daily: Some(day), vows: vec![], ..Default::default() });
            for _ in 0..spin {
                g.rng.next_u64();
            }
            while g.depth < map::HOLLOWS_DEPTH {
                g.descend();
            }
            let cracks: Vec<usize> = (0..g.map.tiles.len()).filter(|&i| g.map.decor[i] == map::Decor::Embers).collect();
            (g.map.braziers.clone(), cracks)
        };
        let (a, b) = (seen(1, 0), seen(2, 50));
        assert!(!a.0.is_empty() && !a.1.is_empty());
        assert_eq!(a, b);
    }

    #[test]
    fn stepping_onto_a_flaring_crack_burns_and_monsters_wait_out_the_warning() {
        let (mut g, crack) = by_a_crack();
        let hp = g.actors[0].hp;
        let wait = until(&g, crack, |e| e == map::Ember::Flaring);
        g.time += wait + 0.05;
        // A monster won't step onto a crack that is flaring...
        let from =
            DIRS8.into_iter().map(|d| crack + d).find(|&p| g.map.tile(p).walkable() && p != g.actors[0].pos).unwrap();
        g.actors.push(Actor::new(Kind::Rat, from, 8));
        let dir = crack - from;
        if dir.abs().max_element() == 1 && g.map.can_step(from, dir) {
            assert!(!g.try_act(1, dir), "a rat steps onto a flaring crack");
            assert_eq!(g.actors[1].pos, from);
        }
        // ...but the player may, and a knockback or a drag lands them there just the same.
        g.actors.truncate(1);
        let player = &mut g.actors[0];
        player.pos = crack;
        g.on_player_moved();
        assert!(g.actors[0].hp < hp, "stepping onto a flaring crack burns");
        // Dormant cracks are safe underfoot.
        let (mut g, crack) = by_a_crack();
        let hp = g.actors[0].hp;
        g.time += until(&g, crack, |e| e == map::Ember::Dormant) + 0.01;
        g.actors[0].pos = crack;
        g.on_player_moved();
        assert_eq!(g.actors[0].hp, hp);
    }

    #[test]
    fn killing_grants_xp_and_removes_monster() {
        let mut g = duel(Kind::Rat, 1);
        g.actors[1].hp = 1;
        g.actors[1].cooldown = 100.0;
        let dir = g.actors[1].pos - g.actors[0].pos;
        g.update(DT, &Input { dir, ..Default::default() });
        assert_eq!(g.actors.len(), 1);
        assert_eq!((g.kills, g.xp), (1, 1));
    }

    /// A rat standing next to the player with `hp` left, held passive, and the
    /// direction from the player to it.
    fn sparring(kind: Kind, hp: i32) -> (Game, IVec2) {
        let mut g = duel(kind, 1);
        g.actors[1].cooldown = 100.0;
        (g.actors[1].hp, g.actors[1].max_hp) = (hp, hp);
        g.hit_feel = true;
        let d = g.actors[1].pos - g.actors[0].pos;
        (g, d)
    }

    #[test]
    fn a_blow_holds_the_game_still_for_a_beat() {
        let (mut g, _) = sparring(Kind::Slime, 1000);
        g.attack(0, 1);
        let held = g.hitstop;
        assert!((HITSTOP_HIT..=HITSTOP_CRIT).contains(&held), "a hit holds {held}");
        // Nothing moves while it runs, then the game carries on.
        let time = g.time;
        g.update(DT, &Input::default());
        assert_eq!(g.time, time, "time stands still");
        assert!(g.hitstop < held);
        for _ in 0..20 {
            g.update(DT, &Input::default());
        }
        assert!(g.time > time, "and starts again");

        // A kill is held the longest; the lamplighter's own death is not held at all.
        let (mut g, _) = sparring(Kind::Rat, 1);
        g.attack(0, 1);
        assert_eq!(g.hitstop, HITSTOP_KILL);
        let (mut g, _) = sparring(Kind::Rat, 1);
        g.actors[0].hp = 1;
        g.attack(1, 0);
        assert!(g.dead);
        assert_eq!(g.hitstop, 0.0);

        // Switched off (the Screen shake option), blows hold nothing.
        let (mut g, _) = sparring(Kind::Slime, 1000);
        g.hit_feel = false;
        g.attack(0, 1);
        assert_eq!(g.hitstop, 0.0);
    }

    #[test]
    fn a_blow_flashes_white_then_red_and_throws_the_figures() {
        let (mut g, d) = sparring(Kind::Slime, 1000);
        g.attack(0, 1);
        let (player, slime) = (&g.actors[0], &g.actors[1]);
        assert!(slime.flash > FLASH_RED, "white comes first");
        assert_eq!(slime.squash, d.as_vec2().normalize(), "squashed along the blow");
        assert!((player.bump.length() - LUNGE).abs() < 1e-4, "the attacker lunges");
        assert!(slime.bump.dot(d.as_vec2()) > 0.0, "the target is driven back from it");
        // It settles: red, then nothing, and the squash relaxes.
        for _ in 0..60 {
            g.update(DT, &Input::default());
        }
        let slime = &g.actors[1];
        assert_eq!(slime.flash, 0.0);
        assert!(slime.squash.length() < 0.01 && slime.bump.length() < 0.01);
    }

    #[test]
    fn each_kind_comes_apart_its_own_way_and_leaves_remains() {
        for (kind, bit) in [
            (Kind::Skeleton, Bit::Shard),
            (Kind::Slime, Bit::Blob),
            (Kind::Rat, Bit::Puff),
            (Kind::Gloamwing, Bit::Shard),
            (Kind::Cragback, Bit::Blob),
            (Kind::Goblin, Bit::Shard),
        ] {
            let (mut g, _) = sparring(kind, 1);
            let at = g.actors[1].pos;
            g.attack(0, 1);
            assert!(g.particles.iter().any(|p| p.bit == bit), "{kind:?} bursts into {bit:?}s");
            assert_eq!(g.ghosts.len(), 1, "the slain is held a beat as white");
            assert_eq!(g.remains.len(), 1);
            assert_eq!((g.remains[0].kind, g.remains[0].pos), (kind, at));
        }
    }

    #[test]
    fn every_creature_in_the_table_comes_apart() {
        for kind in Kind::all() {
            for spray in kind.stats().gore {
                assert!(!spray.colors.is_empty() && spray.life > 0.0 && spray.speed.0 <= spray.speed.1, "{kind:?}");
            }
            let (mut g, _) = sparring(Kind::Rat, 1000);
            g.death_flair(vec2(2.0, 2.0), kind);
            let expected: usize = kind.stats().gore.iter().map(|s| s.count).sum();
            assert_eq!(g.particles.len(), expected, "{kind:?}");
        }
    }

    #[test]
    fn an_eel_dies_in_a_splash_and_leaves_no_remains() {
        let (mut g, _) = sparring(Kind::Eel, 1);
        g.actors[1].submerged = false;
        g.attack(0, 1);
        assert!(g.particles.iter().any(|p| p.bit == Bit::Blob));
        assert!(g.remains.is_empty());
    }

    #[test]
    fn remains_stay_with_the_level_and_the_save() {
        let (mut g, _) = sparring(Kind::Skeleton, 1);
        g.attack(0, 1);
        let remains = g.remains[0];
        assert_eq!(g.remains.len(), 1);
        g.ascend();
        assert!(g.remains.is_empty(), "other levels show other marks");
        g.descend();
        assert_eq!(g.remains.len(), 1, "back where the fight was");
        assert_eq!((g.remains[0].kind, g.remains[0].pos), (remains.kind, remains.pos));
        // Leaving and resuming the run keeps them, on this level and the ones left.
        let g = crate::save::from_json(&crate::save::to_json(&g)).expect("a saved run loads");
        assert_eq!(g.remains.len(), 1);
        let mut g = g;
        g.ascend();
        g.descend();
        assert_eq!(g.remains.len(), 1);
    }

    #[test]
    fn remains_are_capped_per_level() {
        let (mut g, _) = sparring(Kind::Rat, 1);
        for _ in 0..REMAINS_MAX + 20 {
            g.actors[1].hp = 1;
            g.actors[1].alive = true;
            g.attack(0, 1);
        }
        assert_eq!(g.remains.len(), REMAINS_MAX);
    }

    #[test]
    fn sparks_and_gore_do_not_touch_the_runs_rolls() {
        let (mut a, _) = sparring(Kind::Rat, 1000);
        let (mut b, _) = sparring(Kind::Rat, 1000);
        for kind in [Kind::Skeleton, Kind::Slime, Kind::Rat, Kind::Goblin, Kind::Gloamwing, Kind::Cragback] {
            a.death_flair(vec2(3.0, 3.0), kind);
        }
        assert!(!a.particles.is_empty() && b.particles.is_empty());
        assert_eq!(a.rng.next_u64(), b.rng.next_u64());
    }

    #[test]
    fn the_lamplighter_dies_in_slow_motion_then_the_lamp_gutters_out() {
        let mut g = Game::new(11);
        g.hit_feel = true;
        g.texts.push(FloatText { pos: Vec2::ZERO, text: "9".into(), color: RED, age: 0.0, lane: 0 });
        g.die();
        assert!(g.dead && g.gutter() == 0.0 && g.death_card() == 0.0);
        // Slow: a quarter second of the world's time is a fraction of that on the clock.
        for _ in 0..15 {
            g.update(DT, &Input::default());
        }
        let age = g.texts[0].age;
        assert!(age > 0.0 && age < 0.25 * 0.5, "the world crawls: {age}");
        // Then the lamp gutters, steadily, to black.
        let mut last = 0.0;
        while g.gutter() < 1.0 {
            g.update(DT, &Input::default());
            assert!(g.gutter() >= last);
            last = g.gutter();
            if g.gutter() < 1.0 {
                assert_eq!(g.death_card(), 0.0, "no card while the lamp still gutters");
            }
        }
        assert!(g.death_age >= DEATH_SLOWMO + DEATH_GUTTER);
        while g.death_card() < 1.0 {
            g.update(DT, &Input::default());
        }

        // With the effects off, nothing is slowed.
        let mut g = Game::new(11);
        g.texts.push(FloatText { pos: Vec2::ZERO, text: "9".into(), color: RED, age: 0.0, lane: 0 });
        g.die();
        for _ in 0..15 {
            g.update(DT, &Input::default());
        }
        assert!((g.texts[0].age - 0.25).abs() < 0.02);
    }

    #[test]
    fn levels_fill_up_then_stop_getting_more_crowded() {
        let counts: Vec<i32> = (1..=20).map(roaming_monsters).collect();
        assert!(counts.windows(2).all(|w| w[0] <= w[1]), "never fewer deeper down: {counts:?}");
        assert_eq!(counts[0], 8, "depth 1 as it was");
        assert_eq!(counts[9], MONSTER_CAP, "depth 10 is full");
        assert_eq!(counts[19], MONSTER_CAP, "and no fuller below");
    }

    #[test]
    fn a_kit_starts_a_typical_character_part_way_down() {
        use crate::checkpoint;
        for at in checkpoint::ALL {
            let mut g = Game::new(3);
            g.start_at(at);
            let p = &g.actors[0];
            assert_eq!(g.depth, at.depth, "{}", at.name);
            assert_eq!(
                (g.level, g.gold, g.potions, g.weapon, g.armor),
                (at.level, at.gold, at.potions, at.weapon, at.armor)
            );
            assert_eq!(p.hp, p.max_hp, "{}: health full", at.name);
            assert_eq!(
                p.max_hp,
                30 + 12 * (at.level - 1),
                "{}: health as a level {} lamplighter has it",
                at.name,
                at.level
            );
            assert_eq!(g.curios.len(), at.curios, "{}", at.name);
            assert_eq!(g.has(QUEST.boss.slain), at.depth > QUEST.boss.depth, "{}: the Warden", at.name);
            assert_eq!(g.boss_alive(), at.depth == QUEST.boss.depth, "{}: the Warden's hall", at.name);
            assert!(g.events.is_empty() && g.toast.is_none(), "{}: the climb down earns nothing", at.name);
            assert_eq!(g.messages.len(), 1, "{}: just the kit's own line", at.name);
            assert!(g.is_consistent());
        }
    }

    #[test]
    fn level_up_glows_briefly() {
        let mut g = duel(Kind::Rat, 1);
        g.xp = g.xp_next() - 1;
        g.actors[1].hp = 1;
        g.actors[1].cooldown = 100.0;
        let dir = g.actors[1].pos - g.actors[0].pos;
        g.update(DT, &Input { dir, ..Default::default() });
        assert_eq!((g.level, g.xp), (2, 0));
        assert!(g.level_up_glow() > 0.9, "the glow starts at once");
        assert!(g.sounds.iter().any(|&(s, _)| s == Sfx::LevelUp));
        assert!(g.particles.len() >= LEVEL_UP_SPARKS, "a ring of sparks");
        for _ in 0..(LEVEL_UP_GLOW / DT) as i32 + 2 {
            g.update(DT, &Input::default());
        }
        assert_eq!(g.level_up_glow(), 0.0, "and fades");
    }

    #[test]
    fn runs_start_in_town_and_round_trip_through_the_dungeon() {
        let mut g = Game::new(3);
        assert_eq!((g.depth, g.town_visits, g.npcs.len()), (0, 1, townsfolk::ALL.len()));
        g.descend();
        assert_eq!(g.map.tile(g.player().pos), Tile::StairsUp, "the abbey stair comes down by the ladder");
        g.descend();
        assert_eq!(g.depth, 2);
        assert_eq!(g.map.tile(g.player().pos), Tile::StairsUp);
        g.climb_rope();
        assert_eq!((g.depth, g.town_visits), (0, 2));
        assert_eq!(g.player().pos, g.map.well + ivec2(0, 1), "the rope comes up in the well");
        g.descend_well();
        assert_eq!(g.depth, 2, "the well returns to the deepest level");
        assert_eq!(g.player().pos, g.map.rope);
    }

    /// Comes home by the rope from a first trip to depth 3, one health point left.
    fn home_near_death(seed: u64) -> Game {
        let mut g = Game::new(seed);
        for _ in 0..3 {
            g.descend();
        }
        g.actors[0].hp = 1;
        g.climb_rope();
        g
    }

    /// Stands the player a few paces from `name`.
    fn stand_near(g: &mut Game, name: &str) -> usize {
        let n = g.npcs.iter().position(|n| n.person().name == name).unwrap();
        let spot = g.npcs[n].pos;
        let at = DIRS8.iter().map(|&d| spot + d * 2).find(|&p| g.map.tile(p).walkable() && g.npc_at(p).is_none());
        g.arrive(at.expect("open ground near them"));
        n
    }

    #[test]
    fn the_town_remarks_on_the_last_trip_as_you_pass() {
        let mut g = home_near_death(3);
        assert_eq!(g.hearsay.facts(), [Fact::NearDeath, Fact::NewDepth]);
        let hask = stand_near(&mut g, "Captain Hask");
        for _ in 0..90 {
            g.update(DT, &Input::default());
        }
        assert!(g.npcs[hask].speech.is_some(), "Hask calls out");
        assert!(g.talk.is_none(), "without stopping anyone");
        for _ in 0..(SPEECH_SECS / DT) as i32 + 1 {
            g.update(DT, &Input::default());
        }
        assert!(g.npcs[hask].speech.is_none(), "and has done");
        // Having said it, he greets as usual; Pell, who hasn't, puts it first.
        g.talk_to(hask);
        assert!(g.talk.as_ref().unwrap().news.is_none());
        g.end_talk();
        let pell = g.npcs.iter().position(|n| n.person().name == "Pell").unwrap();
        g.talk_to(pell);
        let talk = g.talk.as_ref().unwrap();
        let news = talk.news.clone().expect("Pell has a view");
        assert!(talk.text(g.deepest).starts_with(&news) && talk.text(g.deepest).len() > news.len());
    }

    #[test]
    fn nobody_remarks_on_a_run_that_has_only_begun_or_goes_on_all_day() {
        let mut g = Game::new(3);
        stand_near(&mut g, "Captain Hask");
        for _ in 0..600 {
            g.update(DT, &Input::default());
        }
        assert_eq!(g.hearsay.called, 0, "there has been no trip to speak of");
        let mut g = home_near_death(3);
        for _ in 0..4 {
            for name in ["Captain Hask", "Pell", "Wren", "Brother Edric", "Mara", "Bram"] {
                stand_near(&mut g, name);
                for _ in 0..600 {
                    g.update(DT, &Input::default());
                }
            }
        }
        assert_eq!(g.hearsay.called, MAX_CALLS, "only so many call out in a visit");
    }

    #[test]
    fn talk_of_the_town_rolls_none_of_the_games_dice() {
        let play = |quiet: bool| {
            let mut g = home_near_death(3);
            if quiet {
                g.hearsay = Hearsay::default();
            }
            stand_near(&mut g, "Captain Hask");
            for _ in 0..600 {
                g.update(DT, &Input::default());
            }
            let spoke = g.hearsay.called > 0;
            (spoke, g.rng.next_u64())
        };
        let ((spoke, a), (silent, b)) = (play(false), play(true));
        assert!(spoke && !silent);
        assert_eq!(a, b, "the dungeon's dice are where they would have been");
    }

    #[test]
    fn what_the_town_knows_is_saved_and_older_saves_do_without() {
        let mut g = home_near_death(3);
        let facts = g.hearsay.facts().to_vec();
        let hask = stand_near(&mut g, "Captain Hask");
        g.talk_to(hask);
        g.talk = None;
        let json = crate::save::to_json(&g);
        assert_eq!(crate::save::from_json(&json).unwrap().hearsay, g.hearsay);
        assert!(json.contains("near_death"), "facts are saved by id");
        assert!(!facts.is_empty());
        let mut old: serde_json::Value = serde_json::from_str(&json).unwrap();
        old["game"].as_object_mut().unwrap().remove("hearsay");
        assert_eq!(crate::save::from_json(&old.to_string()).unwrap().hearsay, Hearsay::default());
    }

    #[test]
    fn what_is_bought_mended_or_rung_in_town_is_news_there() {
        let mut g = home_near_death(3);
        g.gold = 1000;
        g.buy(Ware::Gear(0)).unwrap();
        assert!(g.hearsay.facts().contains(&Fact::Armed));
        g.donate(Restoration::Winch).unwrap();
        assert!(!g.hearsay.facts().contains(&Fact::Mended), "a first gift mends nothing");
        while !g.fund.restored(Restoration::Winch) {
            g.donate(Restoration::Winch).unwrap();
        }
        assert!(g.hearsay.facts().contains(&Fact::Mended));
        g.reach(QUEST.relic.found);
        g.ring_bell();
        assert_eq!(g.hearsay.facts()[0], Fact::BellRung);
        let json = crate::save::to_json(&g);
        assert_eq!(crate::save::from_json(&json).unwrap().hearsay, g.hearsay);
    }

    #[test]
    fn kills_and_finds_are_kept_for_the_town_until_the_next_trip() {
        let mut g = Game::new(3);
        g.descend();
        let rat = Kind::from_id("rat").unwrap();
        for _ in 0..6 {
            g.hearsay.trip.slay(rat.id());
        }
        g.take_curio(CurioId::WickAsh);
        g.climb_rope();
        assert!(g.hearsay.facts().contains(&Fact::Slew) && g.hearsay.facts().contains(&Fact::Found));
        g.descend();
        assert_eq!(g.hearsay.trip.slain.len(), 0);
        // A find that was put down again below isn't spoken of.
        g.take_curio(CurioId::CloversCollar);
        g.curios.retain(|&c| c != CurioId::CloversCollar);
        g.climb_rope();
        assert!(!g.hearsay.facts().contains(&Fact::Found));
    }

    #[test]
    fn leaving_a_roused_warden_standing_is_noticed_at_home() {
        let mut g = Game::new(3);
        while g.depth < QUEST.boss.depth {
            g.descend();
        }
        let boss = g.actors.iter().position(|a| a.kind == QUEST.boss.monster).unwrap();
        g.actors[boss].alert = true;
        g.climb_rope();
        assert!(g.hearsay.facts().contains(&Fact::FledWarden));
    }

    #[test]
    fn the_ladder_climbs_one_level_and_the_rope_goes_to_town() {
        let mut g = Game::new(3);
        for _ in 0..3 {
            g.descend();
        }
        let up = g.player().pos;
        assert_eq!(g.map.tile(up), Tile::StairsUp);
        let rope = g.map.rope;
        assert!((rope - up).abs().max_element() <= 2, "the rope hangs beside the ladder");

        // Standing on the ladder and climbing comes out on the stairs down above.
        g.update(DT, &Input { descend: true, ..Default::default() });
        assert_eq!(g.depth, 2);
        assert_eq!(g.player().pos, g.map.exit);
        g.ascend();
        assert_eq!(g.depth, 1);
        assert_eq!(g.player().pos, g.map.exit);
        // From the first level the ladder leads up to the abbey stair.
        g.ascend();
        assert_eq!(g.depth, 0);
        assert_eq!(g.player().pos, g.map.exit + ivec2(0, 1));

        // The abbey stair comes back down to the first level, whose rope goes
        // straight back to town.
        g.descend();
        assert_eq!((g.depth, g.player().pos), (1, g.map.start));
        g.arrive(g.map.rope);
        g.update(DT, &Input { descend: true, ..Default::default() });
        assert_eq!(g.depth, 0);
        assert!(g.sounds.iter().any(|&(s, _)| s == Sfx::Rope));
    }

    #[test]
    fn levels_are_kept_as_they_were_left() {
        let mut g = Game::new(5);
        g.descend();
        g.descend();
        // Change the level: wound a monster, kill another and take some loot.
        let tiles = g.map.tiles.clone();
        let explored = g.map.explored.iter().filter(|&&e| e).count();
        g.actors[1].hp = 1;
        let wounded = g.actors[1].pos;
        g.kill(2);
        g.actors.retain(|a| a.alive);
        g.items.pop().expect("loot on the floor");
        let monsters: Vec<(Kind, IVec2)> = g.actors[1..].iter().map(|a| (a.kind, a.pos)).collect();
        let items: Vec<IVec2> = g.items.iter().map(|it| it.pos).collect();

        // Down a level and back up the ladder: the same level, as it was.
        g.descend();
        assert_eq!(g.depth, 3);
        g.ascend();
        assert_eq!(g.depth, 2);
        assert_eq!(g.map.tiles, tiles, "the level was regenerated");
        assert!(g.map.explored.iter().filter(|&&e| e).count() >= explored, "the map was forgotten");
        let back: Vec<(Kind, IVec2)> = g.actors[1..].iter().map(|a| (a.kind, a.pos)).collect();
        assert_eq!(back, monsters, "the slain stay dead, the rest stay put, and nothing new spawns");
        let a = g.actors.iter().find(|a| a.pos == wounded).unwrap();
        assert_eq!(a.hp, 1, "wounds are kept");
        let left: Vec<IVec2> = g.items.iter().map(|it| it.pos).collect();
        assert_eq!(left, items, "loot taken stays taken, and what was left is still there");

        // Via town and the well, the deepest level is kept too.
        g.descend();
        let deeper = g.map.tiles.clone();
        g.climb_rope();
        g.descend_well();
        assert_eq!(g.depth, 3);
        assert_eq!(g.map.tiles, deeper);
        assert_eq!(g.player().pos, g.map.rope);

        // A new run starts afresh.
        g.restart();
        g.descend();
        assert_ne!(g.map.tiles, tiles);
    }

    #[test]
    fn the_first_rope_up_drains_the_well_and_opens_it() {
        let mut g = Game::new(3);
        let well = g.map.well;
        assert_eq!(g.map.tile(well), Tile::WellFull);
        assert!(!g.map.tile(well).walkable());

        // Going home by the ladder leaves it full.
        g.descend();
        g.ascend();
        assert_eq!(g.map.tile(well), Tile::WellFull, "nobody has climbed a rope yet");

        for _ in 0..3 {
            g.descend();
        }
        g.climb_rope();
        assert_eq!(g.map.tile(well), Tile::Well);
        // The lamplighter is tied up until out of the well, then stands beside it.
        let south = Input { dir: ivec2(0, 1), ..Default::default() };
        let at = well + ivec2(0, 1);
        let mut frames = 0;
        while g.in_well() {
            assert_eq!(g.player().pos, at);
            g.update(DT, &south);
            frames += 1;
        }
        assert!((frames as f32 * DT - WELL_OUT).abs() <= 2.0 * DT, "{frames} frames");
        assert!(g.sounds.iter().any(|&(s, _)| s == Sfx::WellDrain));
        assert_eq!(g.player().draw, at.as_vec2());

        // The well leads to the deepest level, the abbey stair always to the first.
        g.arrive(well);
        g.update(DT, &Input { descend: true, ..Default::default() });
        assert_eq!((g.depth, g.player().pos), (3, g.map.rope));
        g.sounds.clear();
        g.climb_rope();
        assert!(g.surfacing.is_some_and(|s| !s.drains), "it only drains once");
        g.arrive(g.map.exit);
        g.update(DT, &Input { descend: true, ..Default::default() });
        assert_eq!((g.depth, g.player().pos), (1, g.map.start));

        // A new run finds it full again.
        g.restart();
        assert_eq!(g.map.tile(well), Tile::WellFull);
    }

    #[test]
    fn a_town_saved_with_the_old_pool_gets_its_well() {
        for (deepest, tile) in [(0, Tile::WellFull), (4, Tile::Well)] {
            let mut g = Game::new(3);
            let well = g.map.well;
            for d in [ivec2(0, 0), ivec2(1, 0), ivec2(0, 1), ivec2(1, 1)] {
                g.map.set(well + d, Tile::Water);
            }
            g.deepest = deepest;
            g.mend_well();
            assert_eq!((g.map.tile(well), g.map.tile(well + ivec2(1, 1))), (tile, Tile::Grass));
            assert_eq!(g.well_drained, deepest > 0);
        }
    }

    #[test]
    fn walking_into_a_townsperson_starts_a_conversation() {
        let mut g = Game::new(3);
        let mara = g.npcs[0].pos;
        g.actors[0].pos = mara + ivec2(1, 0);
        g.update(DT, &Input { dir: ivec2(-1, 0), ..Default::default() });
        let talk = g.talk.as_ref().expect("conversation opened");
        assert_eq!(talk.person().name, "Mara");
        assert!(matches!(talk.person().topics[talk.topic].when, townsfolk::When::FirstVisit));
        g.talk_choose(0); // "Show me your wares."
        assert!(g.talk.as_ref().unwrap().shopping);
        g.end_talk();
        assert!(g.talk.is_none());
    }

    /// Bram keeps to the gap in his bar, and walking in from the tavern door
    /// reaches him without ever stepping through the furniture.
    #[test]
    fn the_tavern_keeper_can_be_reached_from_the_door() {
        let mut g = Game::new(3);
        let bram = g.npcs.iter().position(|n| n.person().name == "Bram").expect("a keeper in the tavern");
        let home = g.npcs[bram].pos;
        let door = ivec2(43, 23);
        assert_eq!(g.map.tile(door), Tile::OpenDoor);
        let dist = g.map.distances(door);
        assert_ne!(dist[g.map.idx(home)], i32::MAX, "no way from the tavern door to the bar");
        // Walk the shortest route, one step at a time, up to the keeper.
        g.actors[0].pos = door;
        for _ in 0..40 {
            if g.talk.is_some() {
                break;
            }
            let at = g.player().pos;
            let step = map::DIRS8
                .into_iter()
                .filter(|&d| g.map.can_step(at, d) || at + d == home)
                .min_by_key(|&d| (at + d).distance_squared(home))
                .unwrap();
            g.actors[0].cooldown = 0.0;
            g.update(DT, &Input { dir: step, ..Default::default() });
        }
        assert_eq!(g.talk.as_ref().expect("the keeper speaks").person().name, "Bram");
    }

    #[test]
    fn dialogue_changes_once_you_have_been_below() {
        let mut g = Game::new(3);
        g.descend();
        g.descend();
        g.climb_rope();
        let edric = g.npcs.iter().position(|n| n.person().name == "Brother Edric").unwrap();
        g.talk_to(edric);
        let talk = g.talk.as_ref().unwrap();
        assert!(matches!(talk.person().topics[talk.topic].when, townsfolk::When::Deepest(2)));
        assert!(!talk.text(g.deepest).is_empty());
    }

    #[test]
    fn the_shop_sells_gear_in_tiers() {
        let mut g = Game::new(3);
        assert_eq!(g.stock(Ware::Gear(2)), Stock::Locked("Iron Sword"));
        assert!(g.buy(Ware::Gear(0)).is_ok());
        assert_eq!((g.weapon, g.gold), (1, class::DEFAULT.start.gold - 30));
        assert_eq!(g.stock(Ware::Gear(0)), Stock::Owned);
        assert_eq!(g.stock(Ware::Gear(2)), Stock::TooDear);
        g.gold = 500;
        assert!(g.buy(Ware::Gear(2)).is_ok());
        assert_eq!(g.weapon, 2);
        assert!(g.buy(Ware::Gear(0)).is_err(), "no downgrades");
    }

    #[test]
    fn laying_the_warden_to_rest_takes_fifteen_percent_off_for_good() {
        let mut g = Game::new(3);
        assert_eq!(g.price(Ware::Potion), townsfolk::POTION_PRICE);
        g.reach(QUEST.boss.slain);
        assert_eq!(g.price(Ware::Potion), 10);
        assert_eq!(g.price(Ware::Gear(0)), 26);
        for (i, gear) in townsfolk::GEAR.iter().enumerate() {
            let paid = g.price(Ware::Gear(i));
            assert!((paid - gear.price * 85 / 100).abs() <= 1, "{} costs {paid}", gear.name);
        }

        // The discount is what's charged, and it lasts the rest of the run.
        g.gold = 26;
        assert!(g.buy(Ware::Gear(0)).is_ok());
        assert_eq!(g.gold, 0);
        g.descend();
        g.climb_rope();
        assert_eq!(g.price(Ware::Potion), 10);
    }

    #[test]
    fn weapons_add_damage_and_armor_blocks_it() {
        let mut g = duel(Kind::Rat, 1);
        g.actors[1].hp = 1000;
        g.weapon = 2; // +4
        g.attack(0, 1);
        assert!(1000 - g.actors[1].hp >= g.actors[0].atk.0 + 4);

        g.armor = 2; // Blocks 2; a rat hits for 1-2, so every hit is the minimum 1.
        for _ in 0..10 {
            let before = g.actors[0].hp;
            g.attack(1, 0);
            assert_eq!(before - g.actors[0].hp, 1);
        }
    }

    /// Haunts pull their keepers in, but only about as often as `HAUNT_PULL`
    /// says, and never before their keepers' depth.
    #[test]
    fn haunts_draw_their_own_kind_but_only_loosely() {
        let mut g = Game::new(5);
        g.depth = 6;
        let spot = ivec2(10, 10);
        g.map.haunts.push((spot - IVec2::ONE, IVec2::splat(3), Haunt::Goblins));
        let n = 2000;
        let share = |g: &mut Game, at: IVec2, kind: Kind| {
            (0..n).filter(|_| g.pick_monster_at(at) == kind).count() as f32 / n as f32
        };
        let inside = share(&mut g, spot, Kind::Goblin);
        let outside = share(&mut g, spot + ivec2(20, 0), Kind::Goblin);
        assert!(inside > outside + 0.35 && inside < 0.8, "goblins: {inside} in their haunt, {outside} elsewhere");
        // Not a promise: the rest of the room is still anyone's.
        let others = (0..n).map(|_| g.pick_monster_at(spot)).filter(|&k| k != Kind::Goblin).count();
        assert!(others as f32 > n as f32 * 0.2, "only {others} others in a goblin haunt");
        // A haunt whose keepers haven't arrived yet draws no one.
        g.depth = 3;
        g.map.haunts.push((spot + ivec2(5, 0) - IVec2::ONE, IVec2::splat(3), Haunt::Bats));
        assert!((0..n).all(|_| g.pick_monster_at(spot + ivec2(5, 0)) != Kind::Gloamwing));
    }

    /// Placed monsters really do favour the haunts they're in, over whole levels.
    #[test]
    fn populated_haunts_hold_more_of_their_keepers() {
        let (mut inside, mut keepers) = (0, 0);
        for seed in 0..40 {
            let mut g = Game::new(seed);
            for _ in 0..3 {
                g.descend();
            }
            for a in &g.actors[1..] {
                if g.map.in_closet(a.pos) {
                    continue;
                }
                if let Some(haunt) = g.map.haunt(a.pos) {
                    inside += 1;
                    keepers += (a.kind.haunt() == Some(haunt)) as i32;
                }
            }
        }
        assert!(inside > 50, "only {inside} monsters in haunts");
        let rate = keepers as f32 / inside as f32;
        assert!(rate > 0.3, "keepers are only {rate} of those in their haunts");
    }

    /// A closet's pack mostly dresses it as their haunt, so the pack can be
    /// guessed at from the doorway.
    /// A game on its way down to depth 1 from `seed`.
    fn undercroft(seed: u64) -> Game {
        let mut g = Game::new(seed);
        g.descend();
        assert_eq!(g.depth, 1);
        g
    }

    #[test]
    fn the_first_foe_is_a_lone_rat_on_the_way_down() {
        let mut met = 0;
        for seed in 0..40 {
            let g = undercroft(seed);
            let dist = g.map.distances(g.map.start);
            let route = g.map.route(&dist);
            let loose: Vec<&Actor> = g.actors[1..]
                .iter()
                .filter(|a| a.kind == Kind::Rat && a.closet.is_none() && !a.lurking && route.contains(&a.pos))
                .filter(|a| (7..=13).contains(&dist[g.map.idx(a.pos)]))
                .collect();
            met += !loose.is_empty() as i32;
            assert!(!g.actors[1..].iter().any(|a| dist[g.map.idx(a.pos)] < 7), "seed {seed}: a foe near the ladder");
        }
        assert!(met >= 38, "only {met} of 40 levels put a rat on the way");
    }

    #[test]
    fn the_first_foe_takes_the_place_of_a_roaming_monster() {
        // Depth 1 holds as many roaming monsters as the budget says, the first foe among them.
        let budget = (4 + 2) * 4 / 3;
        for seed in 0..20 {
            let g = undercroft(seed);
            let roaming = g.actors[1..].iter().filter(|a| a.closet.is_none()).count() as i32;
            assert_eq!(roaming, budget, "seed {seed}");
        }
    }

    #[test]
    fn the_larder_is_held_by_rats_and_holds_a_potion() {
        for seed in 0..40 {
            let g = undercroft(seed);
            let n = g.map.stashed.expect("a larder");
            let (min, size) = g.map.closets[n];
            let inside = |p: IVec2| p.cmpge(min).all() && p.cmplt(min + size).all();
            let pack: Vec<&Actor> = g.actors[1..].iter().filter(|a| a.closet == Some(n)).collect();
            assert!((2..=3).contains(&pack.len()), "seed {seed}: {} in the larder", pack.len());
            assert!(pack.iter().all(|a| a.kind == Kind::Rat && a.lurking), "seed {seed}: the keepers are rats");
            let potions = g.items.iter().filter(|i| i.kind == ItemKind::Potion && inside(i.pos)).count();
            assert_eq!(potions, 1, "seed {seed}");
            assert!(g.items.iter().any(|i| matches!(i.kind, ItemKind::Gold(_)) && inside(i.pos)), "seed {seed}");
            // Every tile of it can be reached, and its stores are furnished.
            let dist = g.map.distances(g.map.start);
            for y in min.y..min.y + size.y {
                for x in min.x..min.x + size.x {
                    assert_ne!(dist[g.map.idx(ivec2(x, y))], i32::MAX, "seed {seed}: the larder is shut off");
                }
            }
            let furnished = (min.y..min.y + size.y)
                .flat_map(|y| (min.x..min.x + size.x).map(move |x| ivec2(x, y)))
                .filter(|&p| g.map.decor(p) != Decor::None)
                .count();
            assert!(furnished >= 2, "seed {seed}: a bare larder");
        }
    }

    #[test]
    fn the_landing_holds_a_purse_in_sight_of_the_ladder() {
        for seed in 0..40 {
            let g = undercroft(seed);
            let (min, size) = g.map.rooms[0];
            let purse = g.items.iter().filter(|i| {
                matches!(i.kind, ItemKind::Gold(_))
                    && i.pos.cmpge(min).all()
                    && i.pos.cmplt(min + size).all()
                    && (i.pos - g.map.start).abs().max_element() <= 5
            });
            assert!(purse.count() >= 1, "seed {seed}: no purse");
        }
    }

    #[test]
    fn closets_are_often_dressed_for_their_packs() {
        let (mut closets, mut dressed) = (0, 0);
        for seed in 0..60 {
            let mut g = Game::new(seed);
            for _ in 0..3 {
                g.descend();
            }
            for &(min, size) in &g.map.closets {
                closets += 1;
                let lurkers: Vec<Kind> = g
                    .actors
                    .iter()
                    .filter(|a| a.lurking && a.pos.cmpge(min).all() && a.pos.cmplt(min + size).all())
                    .map(|a| a.kind)
                    .collect();
                assert!(!lurkers.is_empty() && lurkers.iter().all(|&k| k == lurkers[0]), "a closet's pack is one kind");
                if let Some(h) = g.map.haunt(min) {
                    dressed += 1;
                    assert_eq!(lurkers[0].haunt(), Some(h), "the closet's dressing is its pack's");
                }
            }
        }
        assert!(closets >= 8, "only {closets} closets");
        assert!(dressed * 10 >= closets * 5 && dressed < closets, "{dressed} of {closets} closets are dressed");
    }

    #[test]
    fn cavern_monsters_wait_for_their_depths() {
        let mut g = Game::new(5);
        let seen = |g: &mut Game, depth: i32| {
            g.depth = depth;
            (0..400).map(|_| g.pick_monster()).collect::<Vec<Kind>>()
        };
        let shallow = seen(&mut g, 5);
        assert!(!shallow.iter().any(|k| matches!(*k, Kind::Gloamwing | Kind::Cragback)));
        let six = seen(&mut g, 6);
        assert!(six.contains(&Kind::Gloamwing) && !six.contains(&Kind::Cragback));
        let eight = seen(&mut g, 8);
        assert!(eight.contains(&Kind::Gloamwing) && eight.contains(&Kind::Cragback));
    }

    /// A cavern level with only the player, and a `w` x `h` lake in a clearing
    /// carved out of the rock with three clear tiles all round. Returns the game
    /// and the lake's top-left corner.
    fn lake_level(w: i32, h: i32) -> (Game, IVec2) {
        let mut g = Game::new(1);
        g.enter_level(6, Arrival::Ladder);
        g.actors.truncate(1);
        g.items.clear();
        let min = ivec2(20, 20);
        for y in -3..h + 3 {
            for x in -3..w + 3 {
                let lake = (0..w).contains(&x) && (0..h).contains(&y);
                g.map.set(min + ivec2(x, y), if lake { Tile::Water } else { Tile::Floor });
                g.map.set_decor(min + ivec2(x, y), map::Decor::None);
            }
        }
        (g, min)
    }

    fn put_eel(g: &mut Game, at: IVec2) -> usize {
        g.actors.push(Actor::new(Kind::Eel, at, 6));
        g.actors.len() - 1
    }

    fn run(g: &mut Game, secs: f32, input: &Input) {
        for _ in 0..(secs / DT) as i32 {
            g.update(DT, input);
        }
    }

    #[test]
    fn eels_patrol_unseen_and_never_leave_the_water() {
        let (mut g, min) = lake_level(5, 5);
        let e = put_eel(&mut g, min + ivec2(2, 2));
        assert!(g.actors[e].submerged);
        // Three tiles off the lake: far enough that it has no reason to surface.
        put_player(&mut g, min + ivec2(-3, 2));
        let mut moved = false;
        for _ in 0..(20.0 / DT) as i32 {
            g.update(DT, &Input::default());
            let a = &g.actors[e];
            assert_eq!(g.map.tile(a.pos), Tile::Water, "the eel left the lake");
            assert!(a.submerged, "the eel surfaced with the player well away");
            moved |= a.pos != min + ivec2(2, 2);
        }
        assert!(moved, "a patrolling eel should swim about");
    }

    #[test]
    fn an_eel_ambushes_you_as_you_wade_in() {
        let (mut g, min) = lake_level(5, 5);
        let e = put_eel(&mut g, min + ivec2(4, 2));
        put_player(&mut g, min + ivec2(-1, 2));
        // Step into the lake: the eel sweeps in from the far side and bursts out.
        let east = Input { dir: ivec2(1, 0), ..Input::default() };
        let mut surfaced = None;
        for frame in 0..(4.0 / DT) as i32 {
            g.update(DT, &east);
            if !g.actors[e].submerged {
                surfaced = Some(frame);
                break;
            }
        }
        assert!(surfaced.is_some(), "the eel should ambush a wader");
        assert!(g.actors[e].alert);
        assert!(g.messages.iter().any(|m| m.text.contains("surges")));
        assert!(g.sounds.iter().any(|&(s, _)| s == Sfx::Splash));
    }

    #[test]
    fn the_shock_lights_a_small_lake_end_to_end_and_the_player_can_get_out() {
        let (mut g, min) = lake_level(5, 5);
        let e = put_eel(&mut g, min + ivec2(0, 0));
        g.actors[e].submerged = false;
        g.actors[e].alert = true;
        g.actors[e].shock_ready = 0.0;
        g.actors[e].cooldown = 0.5;
        let middle = min + ivec2(2, 2);
        put_player(&mut g, middle);
        run(&mut g, 0.2, &Input::default());
        let a = &g.actors[e];
        assert!(a.shock > 0.0, "the eel should start charging");
        assert_eq!(a.shock_area.len(), 25, "a small lake is shocked in full");
        assert!(a.shock_area.contains(&middle));
        assert!(g.sounds.iter().any(|&(s, _)| s == Sfx::EelCharge));
        // Wade straight out of the lake, west, in the time the charge allows.
        let hp = g.actors[0].hp;
        let west = Input { dir: ivec2(-1, 0), ..Input::default() };
        run(&mut g, eel_shock().windup, &west);
        assert!(!g.map.tile(g.actors[0].pos).eq(&Tile::Water), "the player should have waded clear in a second");
        run(&mut g, 0.3, &Input::default());
        assert_eq!(g.actors[0].hp, hp, "a dodged shock shouldn't hurt");
        assert!(g.actors[e].exposed > 0.0, "a shock that finds no one leaves the eel open");
        assert!(g.sounds.iter().any(|&(s, _)| s == Sfx::EelShock));
    }

    #[test]
    fn a_shock_hurts_and_stuns_whoever_stays_in_the_water() {
        let (mut g, min) = lake_level(5, 5);
        let e = put_eel(&mut g, min + ivec2(0, 0));
        g.actors[e].submerged = false;
        g.actors[e].alert = true;
        g.actors[e].shock_ready = 0.0;
        g.actors[e].cooldown = 0.5;
        put_player(&mut g, min + ivec2(2, 2));
        let hp = g.actors[0].hp;
        run(&mut g, eel_shock().windup + 0.1, &Input::default());
        assert!(g.actors[0].hp < hp, "standing in the lake should cost health");
        assert!(g.actors[0].cooldown > 0.0, "the shock should stagger you");
        assert!(g.messages.iter().any(|m| m.text.contains("shock")));
    }

    #[test]
    fn a_big_lake_is_shocked_only_around_the_eel() {
        let (mut g, min) = lake_level(12, 12);
        let e = put_eel(&mut g, min + ivec2(1, 1));
        let area = g.shock_area(g.actors[e].pos, &eel_shock());
        assert!(!area.is_empty() && area.len() < 144);
        assert!(area.iter().all(|&p| (p - g.actors[e].pos).abs().max_element() <= eel_shock().radius));
        // A wader far across the lake is out of reach, so the eel doesn't charge.
        g.actors[e].submerged = false;
        g.actors[e].alert = true;
        g.actors[e].shock_ready = 0.0;
        put_player(&mut g, min + ivec2(10, 10));
        g.update(DT, &Input::default());
        assert_eq!(g.actors[e].shock, 0.0);
    }

    #[test]
    fn an_eel_bites_from_the_water_but_cannot_shock_the_shore() {
        let (mut g, min) = lake_level(5, 5);
        let e = put_eel(&mut g, min + ivec2(0, 2));
        g.actors[e].submerged = false;
        g.actors[e].alert = true;
        g.actors[e].shock_ready = 0.0;
        put_player(&mut g, min + ivec2(-1, 2));
        let hp = g.actors[0].hp;
        run(&mut g, 2.0, &Input::default());
        assert_eq!(g.actors[e].shock, 0.0, "the shore is out of the shock's reach");
        assert!(g.actors[0].hp < hp, "the eel should bite someone at the water's edge");
        assert_eq!(g.map.tile(g.actors[e].pos), Tile::Water);
    }

    #[test]
    fn eels_are_not_knocked_out_of_the_water() {
        let (mut g, min) = lake_level(5, 5);
        let e = put_eel(&mut g, min + ivec2(0, 2));
        g.knock_back(e, ivec2(-1, 0), KNOCKBACK_STAGGER);
        assert_eq!(g.actors[e].pos, min + ivec2(0, 2));
        g.knock_back(e, ivec2(1, 0), KNOCKBACK_STAGGER);
        assert_eq!(g.actors[e].pos, min + ivec2(1, 2));
    }

    #[test]
    fn an_eel_that_loses_you_slips_back_under() {
        let (mut g, min) = lake_level(5, 5);
        let e = put_eel(&mut g, min + ivec2(2, 2));
        g.actors[e].submerged = false;
        g.actors[e].alert = true;
        // Well beyond torchlight, so the eel can't see the player.
        put_player(&mut g, min + ivec2(-14, 2));
        run(&mut g, 4.0, &Input::default());
        assert!(!g.actors[e].submerged, "it should keep the trail a few seconds");
        run(&mut g, 3.0, &Input::default());
        assert!(g.actors[e].submerged, "it should slip back under once the trail is lost");
        assert!(!g.actors[e].alert);
    }

    #[test]
    fn eels_and_a_charging_shock_survive_a_save() {
        let (mut g, min) = lake_level(5, 5);
        let lurker = put_eel(&mut g, min + ivec2(4, 0));
        let charger = put_eel(&mut g, min + ivec2(0, 4));
        g.actors[charger].submerged = false;
        g.actors[charger].alert = true;
        g.actors[charger].shock_ready = 0.0;
        g.actors[charger].cooldown = 0.5;
        put_player(&mut g, min + ivec2(1, 3));
        run(&mut g, 0.3, &Input::default());
        assert!(g.actors[charger].shock > 0.0 && g.actors[lurker].submerged);
        let json = crate::save::to_json(&g);
        let mut loaded = crate::save::from_json(&json).expect("loads");
        assert_eq!(crate::save::to_json(&loaded), json);
        assert!(loaded.actors[lurker].submerged);
        assert_eq!(loaded.actors[charger].shock_area, g.actors[charger].shock_area);
        // The loaded shock still lands.
        let hp = loaded.actors[0].hp;
        run(&mut loaded, eel_shock().windup, &Input::default());
        assert!(loaded.actors[0].hp < hp, "a shock charging when the run was saved should still land");
    }

    #[test]
    fn deep_rats_and_slimes_stay_in_the_pool_but_are_the_weakest_hitters_there() {
        // Damage per second of one creature of `kind` met on `depth`.
        let dps = |kind: Kind, depth: i32| {
            let a = Actor::new(kind, IVec2::ZERO, depth);
            (a.atk.0 + a.atk.1) as f32 / 2.0 / kind.stats().attack_delay
        };
        for depth in [10, 12, 16, 20] {
            let pool: Vec<Kind> = Kind::spawnable(depth).collect();
            for weak in [Kind::Rat, Kind::Slime] {
                assert!(pool.contains(&weak), "{} is still met on depth {depth}", weak.named());
                for strong in [Kind::Goblin, Kind::Skeleton, Kind::Gloamwing, Kind::Cragback] {
                    assert!(
                        dps(weak, depth) < dps(strong, depth),
                        "on depth {depth} a {} out-hits a {}",
                        weak.named(),
                        strong.named()
                    );
                }
            }
        }
    }

    #[test]
    fn creatures_toughen_for_every_level_below_where_they_first_turn_up() {
        // The eel lives in lakes, not the general pool, but grows from the caverns' first level all the same.
        let base = Kind::Eel.stats().hp;
        assert_eq!(Actor::new(Kind::Eel, IVec2::ZERO, 6).max_hp, base);
        assert_eq!(Actor::new(Kind::Eel, IVec2::ZERO, 9).max_hp, base + 3 * Kind::Eel.stats().growth.hp);
        // Bosses and the player don't.
        assert_eq!(Actor::new(Kind::Warden, IVec2::ZERO, 12).max_hp, Kind::Warden.stats().hp);
        assert_eq!(Actor::new(Kind::Player, IVec2::ZERO, 12).max_hp, Kind::Player.stats().hp);
    }

    #[test]
    fn eels_fill_the_caverns_and_are_uncommon_below() {
        let share = |depths: std::ops::RangeInclusive<i32>| {
            let (mut lakes, mut eels) = (0, 0);
            for seed in 0..40 {
                for depth in depths.clone() {
                    let mut g = Game::new(seed);
                    g.enter_level(depth, Arrival::Ladder);
                    let big = g
                        .map
                        .water_bodies()
                        .into_iter()
                        .filter(|b| b.len() >= Kind::Eel.stats().lair.map_or(0, |l| l.min_water))
                        .count();
                    lakes += big;
                    for a in g.actors.iter().filter(|a| a.kind == Kind::Eel) {
                        assert_eq!(g.map.tile(a.pos), Tile::Water, "an eel spawned on dry land");
                        assert!(a.submerged, "an eel should start out of sight");
                        eels += 1;
                    }
                }
            }
            eels as f32 / lakes.max(1) as f32
        };
        let caverns = share(6..=8);
        let deep = share(9..=12);
        println!("eels per big lake: caverns {caverns:.2}, deeper {deep:.2}");
        assert!(caverns > 0.6, "most big lakes in the caverns should hold an eel ({caverns:.2})");
        assert!(deep > 0.0 && deep < 0.4, "eels should be uncommon below the caverns ({deep:.2})");
        assert_eq!(share(1..=5), 0.0, "no eels in the crypts");
    }

    #[test]
    fn the_deep_monsters_come_on_top_of_a_levels_usual_lot() {
        let count = |g: &Game, kind: Kind| g.actors.iter().filter(|a| a.kind == kind).count();
        for seed in 0..4 {
            let mut g = Game::new(seed);
            while g.depth < 9 {
                g.descend();
            }
            let spitters = |g: &Game| count(g, Kind::Slagspitter);
            assert_eq!((spitters(&g), count(&g, Kind::HollowMother)), (0, 0), "seed {seed}: nothing before depth 10");
            g.descend();
            assert!(spitters(&g) >= 1 && spitters(&g) <= 2, "seed {seed}: {} spitters at depth 10", spitters(&g));
            assert_eq!(count(&g, Kind::HollowMother), 0, "seed {seed}: no mothers before depth 12");
            // The usual lot is all still there.
            let usual = g.actors[1..].iter().filter(|a| !matches!(a.kind, Kind::Slagspitter | Kind::Eel)).count();
            assert!(usual >= ((4 + g.depth * 2) * 4 / 3).min(40) as usize, "seed {seed}: {usual} usual monsters");
            g.descend();
            g.descend();
            assert!(count(&g, Kind::HollowMother) >= 1, "seed {seed}: a mother by depth 12");
            assert!(!g.actors.iter().any(|a| a.kind.is_brood()), "eggs and mites only come from a mother");
        }
        let mut g = Game::new(5);
        g.depth = 14;
        assert!((0..800).map(|_| g.pick_monster()).all(|k| !matches!(k, Kind::Slagspitter | Kind::HollowMother)));
    }

    /// A slagspitter in view a few tiles from the player, roused and ready to lob.
    fn slag_duel(steps: i32) -> Game {
        let mut g = duel(Kind::Slagspitter, steps);
        let a = &mut g.actors[1];
        a.alert = true;
        a.lob_ready = 0.0;
        a.cooldown = 0.0;
        g
    }

    #[test]
    fn the_slagspitter_lobs_at_your_tile_and_holds_its_ground() {
        for steps in 3..=6 {
            let mut g = slag_duel(steps);
            let spitter = g.actors[1].pos;
            g.update(DT, &Input::default());
            let a = &g.actors[1];
            assert!(a.lob > 0.0, "{steps} tiles: it should start a lob");
            assert_eq!(a.lob_at, g.actors[0].pos, "{steps} tiles: aimed at where you stand");
            assert!(g.slag_tiles(a.lob_at).len() >= 2 && g.slag_tiles(a.lob_at)[0] == a.lob_at);
            // While the glob is up it doesn't walk, and afterwards it keeps its distance.
            for _ in 0..(lob().windup / DT) as usize + 30 {
                g.update(DT, &Input::default());
                if g.dead {
                    break;
                }
            }
            assert_eq!(g.actors[1].pos, spitter, "{steps} tiles: it should hold its ground");
        }
    }

    #[test]
    fn standing_in_the_slag_burns_and_stepping_aside_dodges_it() {
        for steps in 3..=6 {
            // Stand still: the landing tile hurts.
            let mut g = slag_duel(steps);
            g.update(DT, &Input::default());
            let hp = g.actors[0].hp;
            for _ in 0..(lob().windup / DT) as usize + 2 {
                g.update(DT, &Input::default());
            }
            assert!(g.actors[0].hp < hp, "{steps} tiles: slag should burn");
            assert_eq!(g.actors[1].lob, 0.0);

            // Step off every tile it splashes: nothing lands.
            let mut g = slag_duel(steps);
            g.update(DT, &Input::default());
            let (hp, p) = (g.actors[0].hp, g.actors[0].pos);
            let splash = g.slag_tiles(g.actors[1].lob_at);
            let d = DIRS8
                .into_iter()
                .find(|&d| g.map.can_step(p, d) && g.occupant(p + d).is_none() && !splash.contains(&(p + d)))
                .expect("somewhere to step");
            g.update(DT, &Input { dir: d, ..Default::default() });
            for _ in 0..(lob().windup / DT) as usize + 2 {
                g.update(DT, &Input::default());
                assert_eq!(g.actors[0].hp, hp, "{steps} tiles: a dodged glob shouldn't hurt");
                if g.actors[1].lob_ready > lob().cooldown - lob().windup {
                    break; // Land before it lobs again.
                }
            }
        }
    }

    #[test]
    fn slag_spatters_the_tiles_beside_the_landing_for_less() {
        let mut centre = slag_duel(4);
        centre.update(DT, &Input::default());
        let at = centre.actors[1].lob_at;
        let arm = *centre.slag_tiles(at).get(1).expect("a tile beside the landing");
        let hp = centre.actors[0].hp;
        centre.actors[1].lob = DT / 2.0;
        centre.update(DT, &Input::default());
        let burnt = hp - centre.actors[0].hp;

        let mut spatter = slag_duel(4);
        spatter.update(DT, &Input::default());
        spatter.actors[1].lob_at = arm;
        let hp = spatter.actors[0].hp;
        spatter.actors[1].lob = DT / 2.0;
        spatter.update(DT, &Input::default());
        let spattered = hp - spatter.actors[0].hp;
        assert!(spattered > 0 && spattered < burnt, "spatter {spattered}, direct {burnt}");
    }

    #[test]
    fn the_slagspitter_fights_up_close_like_the_rest() {
        let mut g = slag_duel(1);
        g.actors[1].cooldown = 0.0;
        g.update(DT, &Input::default());
        assert_eq!(g.actors[1].lob, 0.0, "next to you it strikes rather than lobs");
        assert!(g.actors[1].windup > 0.0);
    }

    /// A hollow-mother in view a few tiles from the player, roused and ready to lay.
    fn mother_duel() -> Game {
        let mut g = duel(Kind::HollowMother, 4);
        let a = &mut g.actors[1];
        a.alert = true;
        a.lay_ready = 0.0;
        a.cooldown = 0.0;
        g
    }

    fn sacs(g: &Game) -> Vec<&Actor> {
        g.actors.iter().filter(|a| a.alive && a.kind == Kind::EggSac).collect()
    }

    #[test]
    fn the_hollow_mother_lays_sacs_beside_itself_but_only_so_many() {
        let mut g = mother_duel();
        let mother = g.actors[1].pos;
        g.update(DT, &Input::default());
        assert!(g.actors[1].lay > 0.0, "it should start straining");
        let site = g.actors[1].lay_at;
        assert_eq!((site - mother).abs().max_element(), 1, "laid at its side");
        assert!(sacs(&g).is_empty(), "not out yet");
        for _ in 0..(lay().time / DT) as usize + 2 {
            g.update(DT, &Input::default());
        }
        assert_eq!(sacs(&g).len(), 1);
        assert_eq!(sacs(&g)[0].pos, site);

        // With a full brood about it, it lays no more.
        let mut g = mother_duel();
        let mother = g.actors[1].pos;
        let spots: Vec<IVec2> = DIRS8
            .into_iter()
            .filter(|&d| g.map.can_step(mother, d) && g.occupant(mother + d).is_none())
            .map(|d| mother + d)
            .take(lay().brood_max)
            .collect();
        assert_eq!(spots.len(), lay().brood_max, "room for a brood");
        for p in spots {
            g.actors.push(Actor::new(Kind::EggSac, p, 1));
        }
        g.update(DT, &Input::default());
        assert_eq!(g.actors[1].lay, 0.0);
    }

    #[test]
    fn an_unbroken_sac_hatches_into_alert_mites() {
        let mut g = duel(Kind::EggSac, 3);
        let at = g.actors[1].pos;
        for _ in 0..(hatch().after / DT) as usize + 3 {
            g.update(DT, &Input::default());
            if g.dead {
                break;
            }
        }
        assert!(sacs(&g).is_empty(), "the sac is spent");
        let mites: Vec<&Actor> = g.actors.iter().filter(|a| a.kind == Kind::Mite).collect();
        assert_eq!(mites.len(), hatch().count);
        assert!(mites.iter().any(|m| m.pos == at), "one mite takes the sac's tile");
        assert!(mites.iter().all(|m| m.alert));
        // Mites are fast and weak.
        let (mite, player) = (Kind::Mite.stats(), Kind::Player.stats());
        assert!(mite.move_delay < player.move_delay && mite.atk.1 <= 2 && mite.hp <= 2);
    }

    #[test]
    fn a_sac_broken_in_time_hatches_nothing_and_pays_nothing() {
        let mut g = duel(Kind::EggSac, 1);
        let at = g.actors[1].pos;
        let (xp, kills) = (g.xp, g.kills);
        let dir = at - g.actors[0].pos;
        g.update(DT, &Input { dir, ..Default::default() });
        assert!(sacs(&g).is_empty(), "one blow breaks it");
        for _ in 0..(hatch().after / DT) as usize + 3 {
            g.update(DT, &Input::default());
        }
        assert!(!g.actors.iter().any(|a| a.kind == Kind::Mite), "a broken sac stays broken");
        assert_eq!((g.xp, g.kills), (xp, kills), "no reward for stamping on eggs");
        assert!(g.items.is_empty() || g.items.iter().all(|it| it.pos != at), "and nothing to loot");
    }

    #[test]
    fn the_deep_monsters_survive_a_save_and_a_long_walk() {
        for seed in 0..4 {
            let mut g = Game::new(seed);
            while g.depth < 12 {
                g.descend();
            }
            // A mother, a spitter and a sac mid-flight, wherever there's room.
            let p = g.actors[0].pos;
            let dist = g.map.distances(p);
            let mut free = (0..dist.len()).filter(|&i| dist[i] >= 3 && dist[i] <= 6 && g.map.tiles[i] == Tile::Floor);
            for kind in [Kind::HollowMother, Kind::Slagspitter, Kind::EggSac] {
                let i = free.next().expect("room near the stair");
                let mut a = Actor::new(kind, g.map.pos(i), g.depth);
                a.alert = true;
                a.lob_ready = 0.0;
                a.lay_ready = 0.0;
                g.actors.push(a);
            }
            let mut rng = Rng::new(seed ^ 0xBEEF);
            let mut input = Input::default();
            for frame in 0..3000 {
                if frame % 15 == 0 {
                    input.dir = if rng.chance(0.33) { IVec2::ZERO } else { ivec2(rng.range(-1, 2), rng.range(-1, 2)) };
                }
                input.restart = g.dead;
                if frame % 500 == 499 {
                    g = crate::save::from_json(&crate::save::to_json(&g)).expect("a saved run loads");
                }
                g.update(DT, &input);
                let hp = g.actors[0].hp;
                assert!(hp <= g.actors[0].max_hp);
            }
        }
    }

    #[test]
    fn the_first_blow_into_an_opening_lands_double() {
        let mut g = duel(Kind::Slime, 1);
        g.actors[1].hp = 100_000;
        g.actors[0].atk = (5, 5);
        let dealt = |g: &mut Game| {
            line_up(g);
            let before = g.actors[1].hp;
            g.attack(0, 1);
            before - g.actors[1].hp
        };
        // A blow on a monster that is not open is an ordinary one (5, or 10 on a crit).
        g.actors[1].exposed = 0.0;
        assert!([5, 10].contains(&dealt(&mut g)));
        // Once its swing has found no one it is open, and the first blow in lands double (or double a crit).
        for round in 0..3 {
            g.actors[1].exposed = 2.0;
            g.actors[1].punished = false;
            let first = dealt(&mut g);
            assert!([PUNISH * 5, PUNISH * 10].contains(&first), "round {round}: the opening's first blow did {first}");
            assert!(g.texts.iter().any(|t| t.text == lore::OPENING_STRUCK), "the blow says it found an opening");
            // Only the first: the same opening held open still takes ordinary blows after it.
            g.actors[1].exposed = 2.0;
            let second = dealt(&mut g);
            assert!([5, 10].contains(&second), "round {round}: a second blow into the same opening did {second}");
        }
        // The opening closing resets it: the next whiff can be punished again.
        g.actors[1].exposed = 0.01;
        g.update(0.05, &Input::default());
        assert!(!g.actors[1].punished, "a closed opening forgets it was punished");
    }

    #[test]
    fn words_floating_from_one_spot_stack_on_their_own_lines() {
        let mut g = Game::new(5);
        let at = vec2(4.0, 4.0);
        g.float_text(at, "28!", GOLD);
        g.float_text(at, lore::OPENING_STRUCK, GOLD);
        g.float_text(at, "miss", LIGHTGRAY);
        g.float_text(at, "9", RED);
        let lanes: Vec<u8> = g.texts.iter().map(|t| t.lane).collect();
        assert_eq!(lanes, [0, 1, 2, 3], "four words at once take four lines");
        // A fifth has no line left and shares the first rather than climbing off.
        g.float_text(at, "x", WHITE);
        assert_eq!(g.texts[4].lane, 0);
        // Words elsewhere, or once the earlier ones have drifted away, start at the bottom again.
        g.float_text(at + vec2(5.0, 0.0), "elsewhere", WHITE);
        assert_eq!(g.texts[5].lane, 0);
        g.texts.clear();
        g.float_text(at, "first", WHITE);
        for _ in 0..((TEXT_LANE_HOLD / DT) as usize + 2) {
            g.update(DT, &Input::default());
        }
        g.float_text(at, "later", WHITE);
        assert_eq!(g.texts.last().map(|t| t.lane), Some(0));
        // The one blow that finds an opening says so on its own line above the number.
        let mut g = duel(Kind::Slime, 1);
        g.actors[1].hp = 100_000;
        g.actors[1].exposed = 2.0;
        line_up(&mut g);
        g.attack(0, 1);
        let num = g.texts.iter().find(|t| t.text.trim_end_matches('!').parse::<i32>().is_ok()).expect("a number");
        let tag = g.texts.iter().find(|t| t.text == lore::OPENING_STRUCK).expect("the tag");
        assert!(tag.lane > num.lane, "the tag sits above the number");
    }

    #[test]
    fn the_cragback_shell_turns_blows() {
        let mut g = duel(Kind::Cragback, 1);
        g.actors[1].hp = 1000;
        g.actors[0].atk = (5, 5);
        for _ in 0..20 {
            // With room behind it, so a crit's shove doesn't slam it into a wall.
            line_up(&mut g);
            let before = g.actors[1].hp;
            g.sounds.clear();
            g.attack(0, 1);
            let dealt = before - g.actors[1].hp;
            assert!(dealt == 3 || dealt == 8, "a 5 (or 10 on a crit) less the shell's 2, got {dealt}");
            assert!(g.sounds.iter().any(|&(s, _)| s == if dealt == 3 { Sfx::Deflect } else { Sfx::Crit }));
        }
        g.actors[0].atk = (1, 1);
        line_up(&mut g);
        g.attack(0, 1);
        assert!(g.actors[1].hp < 1000 - 3, "even a feeble blow does 1 damage");
    }

    #[test]
    fn gloamwings_dart_away_after_biting() {
        let mut g = duel(Kind::Gloamwing, 1);
        // Open floor all round, to dart away over.
        let at = g.actors[0].pos;
        for p in (0..g.map.tiles.len()).map(|i| g.map.pos(i)).collect::<Vec<_>>() {
            if (p - at).abs().max_element() <= 5 && p.cmpgt(IVec2::ZERO).all() {
                g.map.set(p, Tile::Floor);
                g.map.set_decor(p, map::Decor::None);
            }
        }
        g.flow = g.map.distances(at);
        let mut bites = 0;
        for _ in 0..(6.0 / DT) as usize {
            let hp = g.actors[0].hp;
            g.update(DT, &Input::default());
            if g.actors[0].hp < hp {
                bites += 1;
                let gap = (g.actors[1].pos - g.actors[0].pos).abs().max_element();
                assert!(gap >= 2, "still in reach after biting");
            }
            g.actors[0].hp = g.actors[0].max_hp; // Outlast it.
        }
        assert!(bites >= 2, "the gloamwing should keep coming back ({bites} bites)");
    }

    #[test]
    fn the_third_tier_follows_steel() {
        let mut g = Game::new(3);
        g.gold = 1000;
        let silvered = Ware::Gear(4);
        assert_eq!(silvered.name(), "Silvered Sword");
        assert_eq!(g.stock(silvered), Stock::Locked("Steel Sword"));
        assert_eq!(g.stock(Ware::Gear(5)), Stock::Locked("Chainmail"));
        for i in [0, 2, 4, 1, 3, 5] {
            assert!(g.buy(Ware::Gear(i)).is_ok(), "{}", Ware::Gear(i).name());
        }
        assert_eq!((g.gear_bonus(Slot::Weapon), g.gear_bonus(Slot::Armor)), (6, 3));
    }

    #[test]
    fn the_fourth_and_fifth_tiers_are_a_sink_for_late_gold() {
        let mut g = Game::new(3);
        g.gold = 10_000;
        assert_eq!(g.stock(Ware::Gear(6)), Stock::Locked("Silvered Sword"));
        assert_eq!(g.stock(Ware::Gear(9)), Stock::Locked("Silverweave Hauberk"));
        for i in 0..10 {
            assert!(g.buy(Ware::Gear(i)).is_ok(), "{}", Ware::Gear(i).name());
        }
        assert_eq!((g.gear_bonus(Slot::Weapon), g.gear_bonus(Slot::Armor)), (10, 5));
        assert_eq!(g.gold, 10_000 - townsfolk::GEAR.iter().map(|x| x.price).sum::<i32>());
        assert!(g.buy(Ware::Gear(8)).is_err(), "no downgrades");
    }

    /// A fresh game at the Warden's level, and the Warden's index.
    #[test]
    fn a_depth_one_closet_holds_at_most_three() {
        let mut checked = 0;
        for seed in 0..60 {
            let mut g = Game::new(seed);
            g.descend();
            for n in 0..g.map.closets.len() {
                let pack = g.actors.iter().filter(|a| a.closet == Some(n)).count() as i32;
                assert!(pack <= CLOSET_PACK_BASE + 1, "seed {seed}: {pack} monsters wait in a depth 1 closet");
                checked += 1;
            }
        }
        assert!(checked > 20, "only {checked} closets seen");
    }

    #[test]
    fn closet_packs_lie_in_wait_until_roused() {
        let mut checked = 0;
        for seed in 0..30 {
            let mut g = Game::new(seed);
            for _ in 0..3 {
                g.descend();
            }
            for (min, size) in g.map.closets.clone() {
                let inside = |p: IVec2| p.cmpge(min).all() && p.cmplt(min + size).all();
                let pack: Vec<usize> = (1..g.actors.len()).filter(|&i| inside(g.actors[i].pos)).collect();
                assert!(pack.len() >= 3, "seed {seed}: a pack of {}", pack.len());
                let kind = g.actors[pack[0]].kind;
                assert!(pack.iter().all(|&i| g.actors[i].kind == kind), "seed {seed}: a mixed pack");
                assert!(g.items.iter().any(|it| inside(it.pos)), "seed {seed}: nothing to guard");
                // Unroused, they stay in the closet rather than wandering off.
                for _ in 0..(6.0 / DT) as usize {
                    g.update(DT, &Input::default());
                }
                let still = pack.iter().filter(|&&i| inside(g.actors[i].pos)).count();
                assert_eq!(still, pack.len(), "seed {seed}: the pack wandered out");
                checked += 1;
            }
        }
        assert!(checked >= 3, "only {checked} closets on depth 3 over 30 seeds");
    }

    /// A level with a pack of three or more walled up, nothing else about, and the
    /// lamplighter too hardy to die, `steps` from the false wall.
    fn before_an_ambush(steps: i32) -> (Game, Vec<usize>) {
        for seed in 0..200 {
            let mut g = Game::new(seed);
            for _ in 0..3 {
                g.descend();
            }
            let Some(ambush) = g.map.ambushes.first().cloned() else { continue };
            let mut k = 0;
            g.actors.retain(|a| {
                k += 1;
                k == 1 || a.closet == Some(ambush.closet)
            });
            let fields: Vec<Vec<i32>> = ambush.front.iter().map(|&p| g.map.distances(p)).collect();
            let near = |i: usize| fields.iter().map(|f| f[i]).min() == Some(steps);
            let at = (0..g.map.tiles.len()).find(|&i| near(i) && g.map.tiles[i] == Tile::Floor);
            let Some(at) = at.filter(|_| g.actors.len() > 3 && ambush.wall.len() > 1) else { continue };
            let at = g.map.pos(at);
            put_player(&mut g, at);
            (g.actors[0].max_hp, g.actors[0].hp) = (9999, 9999);
            g.events.clear();
            let pack = (1..g.actors.len()).collect();
            return (g, pack);
        }
        panic!("no level with an ambush");
    }

    #[test]
    fn a_walled_up_pack_stays_put_and_unseen_until_you_pass_close_by() {
        let (mut g, pack) = before_an_ambush(AMBUSH_REACH + 1);
        for _ in 0..(6.0 / DT) as usize {
            g.update(DT, &Input::default());
        }
        assert_eq!(g.map.ambushes.len(), 1, "sprung from too far off");
        for &i in &pack {
            assert!(!g.actors[i].alert && !g.map.is_visible(g.actors[i].pos), "monster {i} showed itself");
        }
    }

    #[test]
    fn a_sprung_pack_is_all_up_at_once_and_comes_through_the_whole_wall() {
        let (mut g, pack) = before_an_ambush(AMBUSH_REACH);
        let wall = g.map.ambushes[0].wall.clone();
        g.update(DT, &Input::default());
        assert!(g.map.ambushes.is_empty() && wall.iter().all(|&p| g.map.tile(p).walkable()), "the wall still stands");
        assert!(pack.iter().all(|&i| g.actors[i].alert), "some of the pack slept through it");
        assert!(raised(&g, Event::Hint(Hint::Closet)));
        // There is a moment to see them coming, and then they are out in the open around you.
        assert_eq!(g.hits_taken, 0);
        let mut out = 0;
        for _ in 0..(4.0 / DT) as usize {
            g.update(DT, &Input::default());
            out = out.max(pack.iter().filter(|&&i| !g.map.in_closet(g.actors[i].pos)).count());
        }
        assert!(out >= 3 && g.hits_taken > 0, "only {out} of {} came out", pack.len());
    }

    #[test]
    fn a_pack_behind_its_wall_gives_itself_away_with_dust() {
        let (mut g, pack) = before_an_ambush(AMBUSH_REACH + 1);
        let front = g.map.ambushes[0].front[0];
        // Stand in view of the wall, out of reach.
        let dist = g.map.distances(front);
        let wall = g.map.ambushes[0].wall[0];
        let spots: Vec<IVec2> = (0..dist.len()).filter(|&i| (4..=6).contains(&dist[i])).map(|i| g.map.pos(i)).collect();
        let seen = spots.into_iter().any(|p| {
            put_player(&mut g, p);
            g.refresh_view();
            g.map.is_visible(wall)
        });
        assert!(seen, "the wall can't be seen from a few steps off");
        let dusty = |g: &mut Game| {
            g.particles.clear();
            (0..(AMBUSH_STIR * 1.5 / DT) as usize).any(|_| {
                g.update(DT, &Input::default());
                !g.particles.is_empty()
            })
        };
        assert!(dusty(&mut g), "no warning");
        for &i in &pack {
            g.actors[i].alive = false;
        }
        assert!(!dusty(&mut g), "dust with nothing left behind the wall");
    }

    #[test]
    fn a_fallen_wall_lets_the_whole_pack_out_and_you_in() {
        let mut checked = 0;
        for seed in 0..60 {
            let mut g = Game::new(seed);
            for _ in 0..1 + seed % 9 {
                g.descend();
            }
            while let Some(a) = g.map.ambushes.first().cloned() {
                g.spring_ambush(0);
                let dist = g.map.distances(g.map.start);
                for &p in a.wall.iter().chain(&a.front) {
                    assert_ne!(dist[g.map.idx(p)], i32::MAX, "seed {seed}: the breach at {p} is blocked");
                }
                let pack = g.actors.iter().filter(|x| x.closet == Some(a.closet)).map(|x| x.pos);
                // A level's other closet may be walled up yet.
                let hoard = g.items.iter().map(|it| it.pos).filter(|&p| g.map.in_closet(p) && !g.map.walled_up(p));
                for p in pack.chain(hoard) {
                    assert_ne!(dist[g.map.idx(p)], i32::MAX, "seed {seed}: {p} is shut in");
                }
                checked += 1;
            }
        }
        assert!(checked >= 10, "only {checked} ambushes");
    }

    #[test]
    fn a_saved_run_keeps_its_closets_walled_up() {
        let (g, _) = before_an_ambush(6);
        let loaded = crate::save::from_json(&crate::save::to_json(&g)).expect("loads");
        assert_eq!(loaded.map.ambushes, g.map.ambushes);
    }

    /// A depth-1 game with the monsters cleared, a shut door, and the two tiles
    /// either side of it, `(outside, inside)`, both open floor.
    fn door_level() -> (Game, IVec2, IVec2, IVec2) {
        for seed in 0..200 {
            let mut g = Game::new(seed);
            g.descend();
            g.actors.truncate(1);
            for k in 0..g.map.doors.len() {
                let p = g.map.doors[k].pos;
                if g.map.tile(p) != Tile::Door {
                    continue;
                }
                let d = [ivec2(1, 0), ivec2(0, 1)].into_iter().find(|&d| g.map.tile(p + d).walkable());
                if let Some(d) = d {
                    return (g, p, p - d, p + d);
                }
            }
        }
        panic!("no level with a shut door");
    }

    fn put_player(g: &mut Game, at: IVec2) {
        let p = &mut g.actors[0];
        p.pos = at;
        p.draw = at.as_vec2();
        p.cooldown = 0.0;
        g.refresh_view();
    }

    fn push(dir: IVec2) -> Input {
        Input { dir, ..Input::default() }
    }

    #[test]
    fn a_shut_door_blocks_sight_and_takes_a_moment_to_open() {
        let (mut g, door, before, beyond) = door_level();
        put_player(&mut g, before);
        assert!(!g.map.is_visible(beyond), "saw through a shut door");
        let d = door - before;
        g.update(DT, &push(d));
        assert_eq!(g.map.tile(door), Tile::OpenDoor, "the door stayed shut");
        assert_eq!(g.actors[0].pos, before, "walked through a shut door");
        assert!(g.actors[0].cooldown > DOOR_TIME - 0.1, "opening was instant");
        assert!(g.map.doors.iter().any(|w| w.pos == door && w.tampered), "an opened door isn't marked");
        for _ in 0..(DOOR_TIME / DT) as usize + 2 {
            g.update(DT, &Input::default());
        }
        g.update(DT, &push(d));
        assert_eq!(g.actors[0].pos, door, "couldn't walk through the open door");
        g.update(DT, &Input::default());
        assert!(g.map.is_visible(beyond), "an open door still blocks sight");
    }

    /// Puts a rat of the given kind of mind at `at`, a patroller if asked.
    fn rat_at(g: &mut Game, at: IVec2, patrol: bool) -> usize {
        let mut a = Actor::new(Kind::Rat, at, 1);
        a.patrol = patrol;
        a.cooldown = 0.0;
        g.actors.push(a);
        g.actors.len() - 1
    }

    #[test]
    fn wanderers_cannot_open_doors_but_patrollers_can_and_shut_them_behind() {
        let (mut g, door, before, beyond) = door_level();
        // Far from the player, so it isn't noticed.
        let start = g.map.start;
        put_player(&mut g, start);
        let d = door - before;
        let stray = rat_at(&mut g, before, false);
        assert!(!g.try_act(stray, d), "a wandering rat opened a door");
        assert_eq!(g.map.tile(door), Tile::Door);
        g.actors[stray].alive = false;

        let rat = rat_at(&mut g, before, true);
        assert!(g.try_act(rat, d), "a patroller couldn't open a door");
        assert_eq!(g.map.tile(door), Tile::OpenDoor);
        assert!(g.map.doors.iter().any(|w| w.pos == door && !w.tampered && w.closing > 0.0));
        g.actors[rat].pos = beyond; // It walks on through.
        for _ in 0..((DOOR_CLOSE_DELAY + 0.5) / DT) as usize {
            g.update_doors(DT);
        }
        assert_eq!(g.map.tile(door), Tile::Door, "the patroller left the door open");
    }

    #[test]
    fn a_door_is_not_shut_on_someone_standing_in_it() {
        let (mut g, door, before, _) = door_level();
        let start = g.map.start;
        put_player(&mut g, start);
        let rat = rat_at(&mut g, before, true);
        assert!(g.try_act(rat, door - before));
        g.actors[rat].pos = door;
        for _ in 0..((DOOR_CLOSE_DELAY + 1.0) / DT) as usize {
            g.update_doors(DT);
        }
        assert_eq!(g.map.tile(door), Tile::OpenDoor, "the door shut on the patroller");
    }

    #[test]
    fn a_patroller_who_finds_a_door_left_open_goes_hunting() {
        let (mut g, door, before, beyond) = door_level();
        let away = g.map.distances(door);
        let far = (0..away.len()).filter(|&i| away[i] != i32::MAX).max_by_key(|&i| away[i]).unwrap();
        let far = g.map.pos(far);
        put_player(&mut g, far);
        // The lamplighter has been through: the door stands open, marked.
        g.map.set(door, Tile::OpenDoor);
        g.map.doorway(door).unwrap().tampered = true;
        let rat = rat_at(&mut g, before, true);
        g.actors[rat].cooldown = 5.0;
        let alert_before = g.actors[rat].alert;
        g.update_monsters(DT);
        assert!(!alert_before && g.actors[rat].alert, "the patroller didn't notice the open door");
        // A door that was open from the start raises no alarm.
        g.actors[rat].alert = false;
        g.map.doorway(door).unwrap().tampered = false;
        g.update_monsters(DT);
        assert!(!g.actors[rat].alert, "a door that was always open alarmed it");
        let _ = beyond;
    }

    #[test]
    fn patrollers_walk_rounds_of_the_level() {
        let mut g = Game::new(5);
        for _ in 0..4 {
            g.descend();
        }
        let patrols: Vec<usize> = (1..g.actors.len()).filter(|&i| g.actors[i].patrol).collect();
        assert!(!patrols.is_empty(), "no patrollers on the level");
        let (mut patrolling, mut total) = (0, 0);
        for seed in 0..30 {
            let mut g = Game::new(seed);
            for _ in 0..4 {
                g.descend();
            }
            patrolling += g.actors.iter().filter(|a| a.patrol).count();
            total += g.actors.len() - 1;
        }
        let share = patrolling as f32 / total as f32;
        assert!((0.12..=0.3).contains(&share), "{share:.2} of monsters patrol");
        // Out of the player's sight they roam, covering a good deal of the level.
        g.actors[0].hp = 100_000;
        g.actors[0].max_hp = 100_000;
        let start: Vec<IVec2> = patrols.iter().map(|&i| g.actors[i].pos).collect();
        let mut seen: Vec<std::collections::HashSet<IVec2>> = patrols.iter().map(|_| Default::default()).collect();
        for _ in 0..(90.0 / DT) as usize {
            g.update(DT, &Input::default());
            for (k, &i) in patrols.iter().enumerate() {
                seen[k].insert(g.actors[i].pos);
            }
        }
        let roamed = patrols
            .iter()
            .enumerate()
            .filter(|&(k, &i)| {
                g.actors[i].alive && g.actors[i].alert
                    || seen[k].iter().any(|&p| (p - start[k]).abs().max_element() > 10)
            })
            .count();
        assert!(roamed >= 1, "no patroller ever left its corner");
        assert_invariants(&g);
    }

    fn warden_level(seed: u64) -> (Game, usize) {
        let mut g = Game::new(seed);
        for _ in 0..QUEST.boss.depth {
            g.descend();
        }
        let w = g.actors.iter().position(|a| a.kind == Kind::Warden).expect("the Warden is here");
        (g, w)
    }

    #[test]
    fn the_warden_keeps_the_stair_down() {
        for seed in 0..8 {
            let (mut g, w) = warden_level(seed);
            assert_eq!(g.actors.iter().filter(|a| a.kind == Kind::Warden).count(), 1);
            assert_eq!((g.actors[w].pos - g.map.exit).abs().max_element(), 1, "seed {seed}: Warden not by the stair");
            assert_eq!(g.sign.lines[0], QUEST.boss.sign[0]);

            // It holds its post while unroused, and the stair won't take you past it.
            let post = g.actors[w].pos;
            for _ in 0..(3.0 / DT) as usize {
                g.update(DT, &Input::default());
            }
            if !g.actors[w].alert {
                assert_eq!(g.actors[w].pos, post, "seed {seed}: Warden wandered off");
            }
            g.actors[0].pos = g.map.exit;
            g.sounds.clear();
            g.update(DT, &Input { descend: true, ..Default::default() });
            assert_eq!(g.depth, QUEST.boss.depth, "seed {seed}: descended past the Warden");
            assert!(g.sounds.iter().any(|&(s, _)| s == Sfx::Denied));
        }
        let mut g = Game::new(1);
        for _ in 0..QUEST.boss.depth - 1 {
            g.descend();
            assert!(!g.boss_alive(), "the Warden only appears at depth {}", QUEST.boss.depth);
        }
    }

    #[test]
    fn the_warden_is_met_in_its_hall_with_only_its_guards() {
        for seed in 0..8 {
            let (g, w) = warden_level(seed);
            assert!(g.map.in_hall(g.actors[w].pos), "seed {seed}: Warden outside its hall");
            let guards = (g.actors.len() - 2) / GUARD_SHARE as usize + 1;
            let others = g.actors[1..].iter().filter(|a| a.kind != Kind::Warden && g.map.in_hall(a.pos)).count();
            assert!(others <= guards, "seed {seed}: {others} monsters waiting in the Warden's hall");
        }
    }

    /// The Warden's hall with only the player and the Warden in it, the player
    /// a few paces off in the chain's reach, the Warden roused and its chain ready.
    fn chain_duel(seed: u64) -> (Game, usize) {
        let mut g = Game::new(seed);
        g.meet_boss();
        g.actors.retain(|a| matches!(a.kind, Kind::Player | Kind::Warden));
        let w = 1;
        g.actors[w].alert = true;
        g.actors[w].chain_ready = 0.0;
        g.actors[w].cooldown = 0.0;
        g.update(DT, &Input::default());
        assert!(g.actors[w].chain > 0.0, "seed {seed}: the Warden should start swinging its chain");
        assert!(g.actors[w].chain_path.contains(&g.actors[0].pos));
        (g, w)
    }

    #[test]
    fn the_warden_chain_drags_you_in() {
        for seed in 0..6 {
            let (mut g, w) = chain_duel(seed);
            let hp = g.actors[0].hp;
            for _ in 0..(warden_chain().windup / DT) as usize + 2 {
                g.update(DT, &Input::default());
            }
            assert!(g.actors[0].hp < hp, "seed {seed}: the chain should hurt");
            let gap = (g.actors[0].pos - g.actors[w].pos).abs().max_element();
            assert_eq!(gap, 1, "seed {seed}: the chain should drag you to the Warden's feet");
            assert!(g.actors[w].chain_path.is_empty());
        }
    }

    #[test]
    fn stepping_off_the_chain_dodges_it() {
        for seed in 0..6 {
            let (mut g, w) = chain_duel(seed);
            let (hp, p) = (g.actors[0].hp, g.actors[0].pos);
            let path = g.actors[w].chain_path.clone();
            let d = DIRS8
                .into_iter()
                .find(|&d| g.map.can_step(p, d) && !path.contains(&(p + d)))
                .expect("somewhere to step");
            g.update(DT, &Input { dir: d, ..Default::default() });
            for _ in 0..(warden_chain().windup / DT) as usize + 2 {
                g.update(DT, &Input::default());
            }
            assert_eq!(g.actors[0].hp, hp, "seed {seed}: a dodged chain shouldn't hurt");
            assert_eq!(g.actors[0].pos, p + d, "seed {seed}: a dodged chain shouldn't drag");
            assert!(g.actors[w].exposed > 0.0, "seed {seed}: a slack chain leaves an opening");
        }
    }

    /// The Warden's hall with only the player and the Warden in it, the player at
    /// the Warden's side with room behind them, and the Warden roused and its
    /// cleave ready. Returns the game and the Warden's index, before the heave.
    fn cleave_duel(seed: u64) -> (Game, usize) {
        let mut g = Game::new(seed);
        g.meet_boss();
        g.actors.retain(|a| matches!(a.kind, Kind::Player | Kind::Warden));
        let w = 1;
        let post = g.actors[w].pos;
        let d = DIRS8
            .into_iter()
            .find(|&d| g.map.can_step(post, d) && g.map.can_step(post + d, d))
            .expect("room beside the Warden");
        let p = &mut g.actors[0];
        p.pos = post + d;
        p.draw = p.pos.as_vec2();
        g.refresh_view();
        let a = &mut g.actors[w];
        a.alert = true;
        a.cleave_ready = 0.0;
        a.chain_ready = 10.0;
        a.cooldown = 1.0;
        (g, w)
    }

    #[test]
    fn the_warden_cleaves_across_the_tiles_beside_you() {
        for seed in 0..6 {
            let (mut g, w) = cleave_duel(seed);
            g.update(DT, &Input::default());
            let (a, p) = (&g.actors[w], g.actors[0].pos);
            assert!(a.cleave > 0.0, "seed {seed}: the Warden should heave for a cleave, even mid-recovery");
            assert!(a.cleave_arc.contains(&p), "seed {seed}: the cleave should be aimed at you");
            assert!(a.cleave_arc.len() <= 3);
            assert!(a.cleave_arc.iter().all(|&t| (t - a.pos).abs().max_element() == 1));
        }
        // In the open, aimed east, it sweeps north-east, east and south-east.
        let (g, _) = cleave_duel(1);
        let from = (0..g.map.tiles.len())
            .map(|i| g.map.pos(i))
            .find(|&p| g.map.in_hall(p) && DIRS8.iter().all(|&d| g.map.can_step(p, d)))
            .expect("open floor in the Warden's hall");
        let arc = g.cleave_arc(from, ivec2(1, 0));
        assert_eq!(arc, vec![from + ivec2(1, -1), from + ivec2(1, 0), from + ivec2(1, 1)]);
    }

    #[test]
    fn the_warden_cleave_hits_hard_and_throws_you_back() {
        for seed in 0..6 {
            let (mut g, w) = cleave_duel(seed);
            // Sturdy enough to live through the blow, so the throw-back is what's judged.
            g.actors[0].max_hp = 500;
            g.actors[0].hp = 500;
            let (hp, p) = (g.actors[0].hp, g.actors[0].pos);
            let back = (p - g.actors[w].pos).signum();
            for _ in 0..(warden_cleave().windup / DT) as usize + 2 {
                g.update(DT, &Input::default());
            }
            let (lo, _) = g.actors[w].atk;
            let floor = lo * warden_cleave().damage.0 / warden_cleave().damage.1 - g.gear_bonus(Slot::Armor);
            assert!(hp - g.actors[0].hp >= floor, "seed {seed}: a cleave should hit harder than a blow");
            assert_eq!(g.actors[0].pos, p + back, "seed {seed}: the cleave should throw you back a pace");
            assert!(g.actors[w].cleave_arc.is_empty());
        }
    }

    #[test]
    fn stepping_out_of_the_cleave_dodges_it() {
        for seed in 0..6 {
            let (mut g, w) = cleave_duel(seed);
            g.update(DT, &Input::default());
            let (hp, p) = (g.actors[0].hp, g.actors[0].pos);
            let arc = g.actors[w].cleave_arc.clone();
            let d = DIRS8
                .into_iter()
                .find(|&d| g.map.can_step(p, d) && g.occupant(p + d).is_none() && !arc.contains(&(p + d)))
                .expect("somewhere to step");
            g.update(DT, &Input { dir: d, ..Default::default() });
            for _ in 0..(warden_cleave().windup / DT) as usize + 2 {
                g.update(DT, &Input::default());
            }
            assert_eq!(g.actors[0].hp, hp, "seed {seed}: a dodged cleave shouldn't hurt");
            assert_eq!(g.actors[0].pos, p + d, "seed {seed}: a dodged cleave shouldn't throw you");
            assert!(g.actors[w].exposed > 0.0, "seed {seed}: a whiffed cleave leaves an opening");
            assert_eq!(g.actors[w].cleave, 0.0, "seed {seed}: no second cleave straight after a whiff");
        }
    }

    #[test]
    fn a_pillar_between_you_brings_it_down_on_the_warden() {
        for seed in 0..6 {
            let (mut g, w) = chain_duel(seed);
            g.actors[w].chain = 0.0;
            g.actors[w].chain_path.clear();
            let spot = (0..g.map.tiles.len()).map(|i| g.map.pos(i)).find(|&q| g.map.open(q) && g.lures(w, q));
            let p = spot.expect("somewhere behind a pillar");
            g.actors[0].pos = p;
            g.actors[w].chain_ready = 0.0;
            g.actors[w].cooldown = 0.0;
            g.update(DT, &Input::default());
            let path = g.actors[w].chain_path.clone();
            assert!(path.iter().any(|&q| g.pillar(q)), "seed {seed}: the cast goes through the pillar");
            let d = DIRS8
                .into_iter()
                .find(|&d| g.map.can_step(p, d) && !path.contains(&(p + d)))
                .expect("somewhere to step");
            g.update(DT, &Input { dir: d, ..Default::default() });
            for _ in 0..(warden_chain().windup / DT) as usize + 2 {
                g.update(DT, &Input::default());
            }
            let a = &g.actors[w];
            assert_eq!(g.pillars_standing(), 3, "seed {seed}");
            assert_eq!(a.hp, a.max_hp - a.max_hp / 5, "seed {seed}: the pillar is what hurts it");
            assert!(a.reeling > 0.0 && g.mail(w).is_none(), "seed {seed}: and leaves it open");
        }
    }

    #[test]
    fn the_warden_mail_turns_blows_while_pillars_stand() {
        let (mut g, w) = chain_duel(2);
        g.actors[0].atk = (30, 30);
        g.rng = Rng::new(7);
        let hit = |g: &mut Game| {
            let hp = g.actors[w].hp;
            g.attack(0, w);
            let dealt = hp - g.actors[w].hp;
            g.actors[w].hp = hp;
            dealt
        };
        let turned = hit(&mut g);
        g.actors[w].reeling = 1.0;
        g.rng = Rng::new(7);
        let open = hit(&mut g);
        assert!(open >= turned * 2, "a reeling Warden takes the blow: {open} against {turned}");
        g.actors[w].reeling = 0.0;
        let (min, size) = g.map.hall.unwrap();
        for k in 0..size.x * size.y {
            g.map.set(min + ivec2(k % size.x, k / size.x), Tile::Floor);
        }
        assert!(g.mail(w).is_none(), "with no pillar left, the mail is split");
    }

    #[test]
    fn an_unbaited_warden_brings_a_pillar_down_itself() {
        for seed in 0..8 {
            let (mut g, w) = warden_level(seed);
            g.meet_boss();
            g.actors.retain(|a| matches!(a.kind, Kind::Player | Kind::Warden));
            let w = w.min(1);
            g.actors[w].alert = true;
            g.actors[0].max_hp = 5000;
            g.actors[0].hp = 5000;
            for _ in 0..(20.0 / DT) as usize {
                g.update(DT, &Input::default());
                if g.pillars_standing() < 4 {
                    break;
                }
            }
            assert!(g.pillars_standing() < 4, "seed {seed}: no pillar came down");
            assert!(g.actors[w].hp < g.actors[w].max_hp);
        }
    }

    #[test]
    fn beaten_down_on_its_feet_the_warden_goes_berserk_first() {
        for seed in 0..6 {
            let (mut g, w) = chain_duel(seed);
            g.actors[0].max_hp = 500;
            g.actors[0].hp = 500;
            g.actors[w].hp = 1;
            g.attack(0, w);
            assert!(g.boss_alive() && g.actors[w].rage.is_some(), "seed {seed}: not yet");
            assert!(!g.milestones.contains(&QUEST.boss.slain));
            g.attack(0, w);
            assert!(g.boss_alive(), "seed {seed}: blows can't cut the thrashing short");
            let marks = g.actors[w].rage.as_ref().unwrap().marks.clone();
            assert!(marks.contains(&g.actors[0].pos), "seed {seed}: the first fall is aimed at you");
            for _ in 0..(RAGE_WARNING / DT) as usize + 2 {
                g.update(DT, &Input::default());
            }
            assert!(g.actors[0].hp < 500, "seed {seed}: standing under it hurts");
            assert_eq!(g.pillars_standing(), 3, "seed {seed}: one pillar a fall");
            for _ in 0..(4.0 * RAGE_WARNING / DT) as usize {
                g.update(DT, &Input::default());
            }
            assert!(!g.boss_alive() && g.milestones.contains(&QUEST.boss.slain), "seed {seed}");
            assert_eq!(g.pillars_standing(), 0);
        }
    }

    #[test]
    fn a_warden_felled_under_a_pillar_goes_quietly() {
        let (mut g, w) = chain_duel(1);
        g.actors[w].hp = 1;
        g.actors[w].reeling = 1.0;
        g.attack(0, w);
        assert!(!g.boss_alive());
        assert!(g.pillars_standing() > 0);

        // Back on its feet after two pillars, the fight was still won with them.
        let (mut g, w) = chain_duel(1);
        g.actors[w].hp = 1;
        g.actors[w].crushed = 2;
        g.attack(0, w);
        assert!(!g.boss_alive());
    }

    #[test]
    fn laying_the_warden_to_rest_sends_the_clapper_down_the_stair() {
        let (mut g, w) = warden_level(3);
        g.actors[w].hp = 1;
        g.actors[w].reeling = 1.0;
        g.attack(0, w);
        assert!(!g.boss_alive());
        assert!(g.milestones.contains(&QUEST.boss.slain));
        g.actors.retain(|a| a.alive);
        g.update_fall(FALL_DROP);
        assert!(!g.items.iter().any(|it| it.kind == ItemKind::Relic), "not on this floor");

        g.actors[0].pos = g.map.exit;
        g.update(DT, &Input { descend: true, ..Default::default() });
        assert_eq!(g.depth, QUEST.boss.depth + 1);
        let at = g.items.iter().find(|it| it.kind == ItemKind::Relic).map(|it| it.pos).expect("it lies below");
        assert!((at - g.map.start).abs().max_element() <= 1);
        g.ascend();
        assert!(!g.boss_alive());
        g.descend();
        assert_eq!(g.items.iter().filter(|it| it.kind == ItemKind::Relic).count(), 1, "and only once");
    }

    /// The Warden reels and topples before the clapper falls from its robes,
    /// with a clang, and is gone once the fall has played out.
    #[test]
    fn the_warden_falls_before_the_clapper_drops() {
        let heard = |g: &Game, sfx: Sfx| g.sounds.iter().any(|&(s, _)| s == sfx);
        let mut g = Game::new(3);
        g.meet_boss();
        g.actors.retain(|a| matches!(a.kind, Kind::Player | Kind::Warden));
        let w = 1;
        let at = g.actors[w].pos;
        g.actors[w].hp = 1;
        g.actors[w].reeling = 1.0;
        g.attack(0, w);
        assert!(g.fall.as_ref().is_some_and(|f| f.pos == at), "the Warden should fall where it stood");
        assert_eq!(g.banner.as_ref().map(|b| b.lines), Some(QUEST.boss.fallen));
        let clapper = |g: &Game| g.items.iter().any(|it| it.kind == ItemKind::Relic);

        g.sounds.clear();
        while g.fall.as_ref().is_some_and(|f| f.age + DT < FALL_DROP) {
            g.update(DT, &Input::default());
            assert!(!clapper(&g), "the clapper falls only when the Warden hits the floor");
        }
        assert!(!heard(&g, Sfx::Clapper));
        g.update(DT, &Input::default());
        g.update(DT, &Input::default());
        assert!(g.clapper == Clapper::Fallen && heard(&g, Sfx::Clapper), "the clapper drops with a clang");

        for _ in 0..((FALL_END - FALL_DROP) / DT) as usize + 2 {
            g.update(DT, &Input::default());
        }
        assert!(g.fall.is_none(), "the fall plays out");
    }

    /// The town has the clapper once it is hauled up, and it is marked until the bell rings.
    #[test]
    fn taking_the_clapper_is_marked_until_the_bell_rings() {
        let mut g = Game::new(3);
        assert!(!g.carrying_relic());
        g.take_relic();
        assert!(g.carrying_relic());
        let banner = g.banner.as_ref().expect("a banner goes up");
        assert_eq!(banner.lines, QUEST.relic.banner);
        assert_eq!(banner.icon, Some(ts::CLAPPER));
        g.reach(QUEST.finale.reached);
        assert!(!g.carrying_relic(), "once hung, it is no longer carried");
    }

    #[test]
    fn the_warden_recovers_while_you_are_away() {
        let (mut g, w) = warden_level(4);
        let post = g.actors[w].pos;
        g.actors[w].hp = 10;
        g.actors[w].alert = true;
        g.actors[w].pos = g.map.start + ivec2(1, 0);
        g.climb_rope();
        g.descend_well();
        assert_eq!(g.depth, QUEST.boss.depth);
        let w = g.actors.iter().position(|a| a.kind == Kind::Warden).unwrap();
        assert_eq!(g.actors[w].hp, g.actors[w].max_hp, "the Warden's wounds close");
        assert_eq!(g.actors[w].pos, post, "the Warden goes back to its post");
        assert!(!g.actors[w].alert);
    }

    #[test]
    fn the_bell_tower_ladder_leads_up_to_the_belfry_and_back() {
        let space = Input { descend: true, ..Default::default() };
        let mut g = Game::new(5);
        let (town_size, folk) = ((g.map.w, g.map.h), g.npcs.len() + g.walkers.len());
        g.arrive(g.map.tower);
        g.update(DT, &space);
        assert!(g.in_belfry());
        assert_eq!(g.map.tile(g.player().pos), Tile::Hatch);
        assert!(g.npcs.is_empty() && g.walkers.is_empty(), "the townsfolk stay below");
        assert!(g.map.is_visible(g.map.bell + ivec2(0, -1)), "the bell is in sight");

        g.actors[0].cooldown = 0.0;
        g.update(DT, &space);
        assert!(!g.in_belfry());
        assert_eq!(g.player().pos, g.map.tower);
        assert_eq!((g.map.w, g.map.h), town_size);
        assert_eq!(g.npcs.len() + g.walkers.len(), folk);
        assert_eq!(g.depth, 0);
    }

    #[test]
    fn the_town_goes_about_its_day_below_the_belfry() {
        let mut g = Game::new(8);
        g.climb_tower();
        let walkers = |g: &Game| -> Vec<(IVec2, Vec2)> {
            g.town_below().expect("up in the belfry").2.iter().map(|w| (w.pos, w.draw)).collect()
        };
        let start = walkers(&g);
        for _ in 0..60 * 30 {
            g.update(DT, &Input::default());
        }
        assert!(g.in_belfry());
        assert_eq!((g.map.w, g.map.h), (BELFRY.size.x, BELFRY.size.y), "the belfry stays underfoot");
        let now = walkers(&g);
        assert!(now.iter().zip(&start).any(|(w, s)| w.0 != s.0), "nobody moved down in town");
        assert!(now.iter().all(|&(pos, draw)| (draw - pos.as_vec2()).length() < 1.5), "sprites left behind");
        g.leave_belfry();
        assert_eq!(g.player().pos, g.map.tower);
        assert_invariants(&g);
    }

    #[test]
    fn shut_doors_hide_houses_but_the_shop_stands_open() {
        let mut g = Game::new(5);
        g.arrive(ivec2(43, 19)); // Outside a house door.
        assert!(!g.map.is_visible(ivec2(43, 16)), "seen through a shut door");
        g.arrive(ivec2(11, 20)); // Outside the shop.
        assert!(g.map.is_visible(ivec2(11, 16)), "the shop's open door hides its inside");
        assert!(g.map.is_visible(g.map.signs[0].0));
    }

    #[test]
    fn townsfolk_hold_still_for_a_word_while_the_town_bustles() {
        let mut g = Game::new(8);
        let start: Vec<IVec2> = g.walkers.iter().map(|w| w.pos).collect();
        assert_eq!(start.len(), townsfolk::PASSERSBY.len());
        let mut moved = vec![false; start.len()];
        // Stand next to Pell, who shuffles about when left alone.
        let pell = g.npcs.iter().position(|n| n.person().name == "Pell").unwrap();
        let spot = g.npcs[pell].pos;
        let beside = DIRS8.iter().map(|&d| spot + d).find(|&p| g.folk_can_enter(spot, p - spot)).unwrap();
        g.arrive(beside);
        for _ in 0..60 * 60 {
            g.update(DT, &Input::default());
            assert_eq!(g.npcs[pell].pos, spot, "Pell walked off mid-conversation");
            for (k, w) in g.walkers.iter().enumerate() {
                moved[k] |= w.pos != start[k];
            }
            assert_invariants(&g);
        }
        assert!(moved.iter().all(|&m| m), "some passers-by never moved: {moved:?}");
    }

    #[test]
    fn passersby_make_way_when_walked_into() {
        let mut g = Game::new(8);
        let w = g.walkers.iter().position(|w| !w.kind().grazes).unwrap();
        let at = g.walkers[w].pos;
        let from = DIRS8.iter().map(|&d| at + d).find(|&p| g.folk_can_enter(at, p - at)).unwrap();
        g.arrive(from);
        g.walkers[w].timer = 100.0;
        g.update(DT, &Input { dir: at - from, ..Default::default() });
        assert_eq!(g.player().pos, at);
        assert_eq!(g.walkers[w].pos, from, "they swap places");
        assert!(g.talk.is_none());
        assert!(g.messages.iter().any(|m| townsfolk::PASSERSBY[g.walkers[w].what].remarks.contains(&m.text.as_str())));
    }

    #[test]
    fn the_stair_under_the_well_is_flooded_until_the_bell_has_rung() {
        let press = |g: &mut Game| {
            let exit = g.map.exit;
            (g.actors[0].pos, g.actors[0].draw, g.actors[0].cooldown) = (exit, exit.as_vec2(), 0.0);
            g.update(DT, &Input { descend: true, ..Default::default() });
        };
        let mut g = Game::new(3);
        g.set_bell(false);
        while g.depth < WELL_DEPTH {
            g.descend();
        }
        g.actors.truncate(1);
        press(&mut g);
        assert_eq!(g.depth, WELL_DEPTH);
        g.set_bell(true);
        press(&mut g);
        assert_eq!(g.depth, WELL_DEPTH + 1);
    }

    #[test]
    fn the_clapper_rings_the_great_bell_once() {
        let heard = |g: &Game, sfx: Sfx| g.sounds.iter().any(|&(s, _)| s == sfx);
        let pull = Input { descend: true, ..Default::default() };
        let mut g = Game::new(3);
        g.climb_tower();
        assert!(g.in_belfry());
        g.actors[0].pos = g.map.bell;

        g.update(DT, &pull);
        assert!(heard(&g, Sfx::Denied) && !heard(&g, Sfx::Bell), "no clapper, no sound");
        assert!(g.bell_rung_at.is_none());

        g.milestones.push(QUEST.relic.found);
        g.sounds.clear();
        g.update(DT, &pull);
        assert!(heard(&g, Sfx::Bell));
        assert!(g.milestones.contains(&QUEST.finale.reached));
        let rung = g.bell_rung_at.expect("ending card shown");

        g.sounds.clear();
        g.update(DT, &pull);
        assert!(!heard(&g, Sfx::Bell), "it rings only once");
        assert_eq!(g.bell_rung_at, Some(rung));

        g.leave_belfry();
        for name in ["Mara", "Brother Edric", "Captain Hask", "Pell", "Wren"] {
            let n = g.npcs.iter().position(|n| n.person().name == name).unwrap();
            g.talk_to(n);
            let talk = g.talk.take().unwrap();
            let when = talk.person().topics[talk.topic].when;
            assert!(matches!(when, townsfolk::When::Milestone(Milestone::BellRung)), "{name} didn't hear the bell");
        }
    }

    /// Signs should float over darkness on the opening screen, clear of the
    /// HUD (including the controls hint along the bottom, which seed 7's depth-2
    /// sign used to land on). Open caverns occasionally leave no such spot, so
    /// allow a few fallbacks, but never off screen, at its edge, or under the HUD.
    #[test]
    fn level_signs_float_in_the_void_near_the_start() {
        let (mut total, mut over_floor) = (0, 0);
        for seed in 0..20 {
            let mut g = Game::new(seed);
            for _ in 0..10 {
                let (m, sign) = (&g.map, &g.sign);
                total += 1;
                over_floor += sign.covers_floor(m) as i32;

                let text = Rect::new(
                    (sign.min.x - g.player().pos.x) as f32 + 0.5,
                    (sign.min.y - g.player().pos.y) as f32 + 0.5,
                    (sign.size.x - 2) as f32,
                    (sign.size.y - 2) as f32,
                );
                let on_screen = SIGN_SAFE.intersect(text).is_some_and(|r| r.w * r.h >= text.w * text.h - 0.01);
                assert!(on_screen, "seed {seed} depth {}: sign off screen or at its edge ({text:?})", g.depth);
                for hud in SIGN_KEEP_OUT {
                    assert!(
                        hud.intersect(text).is_none_or(|r| r.w * r.h < 1.0),
                        "seed {seed} depth {}: sign under HUD",
                        g.depth
                    );
                }
                g.descend();
            }
        }
        println!("signs over floor: {over_floor}/{total}");
        assert!(over_floor * 20 <= total, "too many signs over floor: {over_floor}/{total}");
    }

    /// Mash random inputs for a while across many seeds and depths.
    #[test]
    fn sheep_keep_to_their_pasture_and_walk_back_when_shoved_out() {
        let mut g = Game::new(4);
        let mid = g.map.pasture;
        let inside = |p: IVec2| (p - mid).abs().max_element() <= PASTURE;
        let sheep: Vec<usize> = (0..g.walkers.len()).filter(|&i| g.walkers[i].kind().grazes).collect();
        assert!(!sheep.is_empty());
        for _ in 0..(120.0 / DT) as usize {
            g.update(DT, &Input::default());
            assert!(sheep.iter().all(|&i| inside(g.walkers[i].pos)), "a sheep left the pasture by itself");
        }
        // Three tiles out, in open grass.
        let out = (0..g.map.tiles.len())
            .map(|i| g.map.pos(i))
            .find(|&p| (p - mid).abs().max_element() == PASTURE + 3 && g.map.tile(p) == Tile::Grass && g.map.open(p))
            .expect("grass outside the pasture");
        g.walkers[sheep[0]].pos = out;
        let back = (0..(300.0 / DT) as usize).any(|_| {
            g.update(DT, &Input::default());
            inside(g.walkers[sheep[0]].pos)
        });
        assert!(back, "a sheep shoved out to {out} never came back");
    }

    #[test]
    fn nobody_and_nothing_starts_on_a_solid_prop() {
        for seed in 0..12 {
            let mut g = Game::new(seed);
            for _ in 0..10 {
                g.descend();
                for a in g.actors.iter().filter(|a| a.alive) {
                    assert!(!g.map.decor(a.pos).blocks(), "seed {seed} depth {}: {:?} in a prop", g.depth, a.kind);
                }
                for it in &g.items {
                    assert!(!g.map.decor(it.pos).blocks(), "seed {seed} depth {}: loot in a prop", g.depth);
                }
            }
        }
    }

    #[test]
    fn random_play_soak() {
        let (mut kills, mut deaths, mut hits_taken) = (0, 0, 0);
        for seed in 0..16 {
            let mut g = Game::new(seed);
            let mut rng = Rng::new(seed ^ 0xC0FFEE);
            let mut input = Input::default();
            for frame in 0..6000 {
                if frame % 15 == 0 {
                    // Stand still a third of the time, or wind-ups would never land.
                    input.dir = if rng.chance(0.33) { IVec2::ZERO } else { ivec2(rng.range(-1, 2), rng.range(-1, 2)) };
                }
                input.quaff = frame % 240 == 0;
                input.flare = frame % 200 == 7;
                // Take stairs down whenever standing on them; climb the ladder or rope now and then.
                input.descend = frame % 60 == 0 && !matches!(g.map.tile(g.player().pos), Tile::StairsUp | Tile::Rope);
                if frame % 1250 == 1249 && g.depth > 0 && !g.dead {
                    if rng.chance(0.5) { g.ascend() } else { g.climb_rope() }
                }
                input.restart = g.dead;
                if g.dead {
                    deaths += 1;
                    kills += g.kills;
                }
                if frame % 1500 == 1499 && !g.dead {
                    g.descend();
                }
                // Suspend and resume the run now and then: it must carry on from any moment.
                if frame % 1000 == 999 {
                    g = crate::save::from_json(&crate::save::to_json(&g)).expect("a saved run loads");
                }
                let hp = g.actors[0].hp;
                g.update(DT, &input);
                if g.actors[0].hp < hp {
                    hits_taken += 1;
                }
                assert_invariants(&g);
            }
            kills += g.kills;
        }
        println!("soak: {kills} kills, {deaths} deaths, {hits_taken} hits taken");
        assert!(kills > 0 && hits_taken > 0, "no combat happened during the soak");
    }

    /// Lays a potion under the player and picks up whatever lies there.
    fn walk_onto_potion(g: &mut Game) {
        let pos = g.actors[0].pos;
        g.items.push(Item { kind: ItemKind::Potion, pos });
        g.on_player_moved();
    }

    #[test]
    fn potions_stop_at_the_carry_cap() {
        let mut g = Game::new(3);
        g.descend();
        g.items.clear();
        g.potions = POTION_CAP - 1;
        walk_onto_potion(&mut g);
        assert_eq!(g.potions, POTION_CAP, "room for one more");
        walk_onto_potion(&mut g);
        assert_eq!(g.potions, POTION_CAP, "a full pack takes no more");
        assert_eq!(g.items.len(), 1, "the potion is left where it lies");
        // Drinking one makes room, and stepping back on picks it up.
        g.potions -= 1;
        g.on_player_moved();
        assert_eq!((g.potions, g.items.len()), (POTION_CAP, 0));
    }

    #[test]
    fn the_provisioner_wont_sell_past_the_cap() {
        let mut g = Game::new(3);
        g.gold = 1000;
        g.potions = POTION_CAP - 1;
        assert_eq!(g.stock(Ware::Potion), Stock::Available);
        assert!(g.buy(Ware::Potion).is_ok());
        assert_eq!(g.stock(Ware::Potion), Stock::Full);
        let gold = g.gold;
        assert!(g.buy(Ware::Potion).is_err());
        assert_eq!((g.potions, g.gold), (POTION_CAP, gold), "no potion, and no gold taken");
    }

    #[test]
    fn each_kind_gives_up_the_trail_after_its_own_memory() {
        let mut times = Vec::new();
        for kind in [Kind::Rat, Kind::Goblin, Kind::Skeleton] {
            let mut g = Game::new(11);
            g.descend();
            g.actors.truncate(1);
            let far = (0..g.map.tiles.len())
                .find(|&i| g.map.tiles[i] == Tile::Floor && !g.map.visible[i])
                .expect("a floor tile out of sight");
            let mut a = Actor::new(kind, g.map.pos(far), 1);
            a.alert = true;
            g.actors.push(a);
            let mut t = 0.0;
            while g.actors[1].alert && t < 20.0 {
                g.update(DT, &Input::default());
                t += DT;
            }
            let memory = kind.stats().memory;
            assert!((t - memory).abs() < 0.3, "{kind:?} gave up after {t}s, not {memory}s");
            times.push(t);
        }
        assert!(times[0] < times[1] && times[1] < times[2], "rats forget first, skeletons last: {times:?}");
    }

    fn potions_on_floor(g: &Game) -> usize {
        g.items.iter().filter(|i| i.kind == ItemKind::Potion).count()
    }

    #[test]
    fn potions_are_scarce_on_the_floor() {
        let seeds = 400;
        let total: usize = (0..seeds)
            .map(|seed| {
                let mut g = Game::new(seed);
                g.descend();
                // Not the one the larder holds: that is a reward for the rats, not the floor's.
                g.items.iter().filter(|i| i.kind == ItemKind::Potion && !g.map.in_closet(i.pos)).count()
            })
            .sum();
        // 1 to 3 potions a level, each kept at POTION_RATE: about 0.7 on average.
        let mean = total as f32 / seeds as f32;
        assert!((0.6..0.8).contains(&mean), "mean potions per level {mean}");
    }

    #[test]
    fn monsters_rarely_drop_potions() {
        let mut g = duel(Kind::Rat, 2);
        let kills = 4000;
        let mut drops = 0;
        for _ in 0..kills {
            g.items.clear();
            g.actors.truncate(1);
            let at = g.actors[0].pos + IVec2::new(1, 0);
            g.actors.push(Actor::new(Kind::Rat, at, 1));
            g.kill(1);
            drops += potions_on_floor(&g);
        }
        let rate = drops as f32 / kills as f32;
        let expected = POTION_DROP * POTION_RATE;
        assert!((rate - expected).abs() < 0.015, "potion drop rate {rate}, expected {expected}");
    }

    #[test]
    fn nearly_every_room_holds_something_and_few_are_plain_boxes() {
        let (mut rooms, mut quiet, mut boxes, mut big) = (0, 0, 0, 0);
        for seed in 0..16 {
            let mut g = Game::new(seed);
            for _ in 1..=map::LAST_CRYPT {
                g.descend();
                rooms += g.map.rooms.len();
                quiet += g.quiet_rooms().len();
                for &(min, size) in g.map.rooms.iter().filter(|r| r.1.min_element() >= 5) {
                    let max = min + size - 1;
                    let corners = [min, max, ivec2(min.x, max.y), ivec2(max.x, min.y)];
                    big += 1;
                    boxes += corners.iter().all(|&c| g.map.tile(c) != Tile::Wall) as usize;
                }
            }
        }
        assert!(quiet * 20 <= rooms, "{quiet} of {rooms} rooms have nothing in them");
        assert!(boxes * 3 <= big, "{boxes} of {big} rooms are plain boxes");
    }

    /// How many rooms of each floor hold nothing at all, and what a floor holds besides:
    /// `cargo test dull_report -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn dull_report() {
        const N: u64 = 40;
        println!("depth  rooms  quiet  gold  foes  floor  passage");
        let mut runs: Vec<Game> = (0..N).map(Game::new).collect();
        for depth in 1..=8 {
            runs.iter_mut().for_each(|g| g.descend());
            let mean = |f: &dyn Fn(&Game) -> usize| runs.iter().map(f).sum::<usize>() as f32 / N as f32;
            let gold = |g: &Game| {
                g.items.iter().map(|i| if let ItemKind::Gold(n) = i.kind { n as usize } else { 0 }).sum::<usize>()
            };
            let outside = |g: &Game| {
                let within = |p: IVec2| g.map.rooms.iter().any(|&(o, s)| p.cmpge(o).all() && p.cmplt(o + s).all());
                (0..g.map.tiles.len()).filter(|&i| g.map.tiles[i].walkable() && !within(g.map.pos(i))).count()
            };
            println!(
                "{depth:>5}  {:>5.1}  {:>5.1}  {:>4.0}  {:>4.1}  {:>5.0}  {:>7.0}",
                mean(&|g| if g.map.rooms.is_empty() { g.map.places.len() } else { g.map.rooms.len() }),
                mean(&|g| g.quiet_rooms().len()),
                mean(&gold),
                mean(&|g| g.actors.len() - 1),
                mean(&|g| g.map.tiles.iter().filter(|t| t.walkable()).count()),
                mean(&outside),
            );
        }
    }

    /// A crypt level with a cracked wall, the lamplighter standing before it and
    /// nothing else about: one over a cache, or one with a way through behind it.
    fn secret_level(cache: bool) -> Game {
        for seed in 0..200 {
            let mut g = Game::new(seed);
            for _ in 0..map::LAST_CRYPT {
                g.descend();
                g.map.secrets.retain(|s| s.cache.is_empty() != cache);
                if let Some(s) = g.map.secrets.first() {
                    let at = s.pos + ivec2(0, 1);
                    g.map.secrets.truncate(1);
                    g.actors.truncate(1);
                    put_player(&mut g, at);
                    return g;
                }
            }
        }
        panic!("no cracked wall in 200 seeds");
    }

    #[test]
    fn some_crypt_levels_hide_a_cracked_wall_over_a_sealed_cache() {
        let (mut levels, mut caches, mut ways) = (0, 0, 0);
        for seed in 0..40 {
            let mut g = Game::new(seed);
            for depth in 1..=map::LAST_CRYPT + 3 {
                g.descend();
                levels += (depth <= map::LAST_CRYPT) as i32;
                let m = &g.map;
                assert!(depth <= map::LAST_CRYPT || m.secrets.is_empty(), "a cracked wall in the caves");
                let reach = m.distances(m.start);
                for s in &m.secrets {
                    assert_eq!(m.tile(s.pos), Tile::Wall);
                    assert_eq!(m.tile(s.pos + ivec2(0, 1)), Tile::Floor, "no floor before the crack");
                    assert!(s.cache.len() <= 2 && s.hits == 0);
                    // With no cache behind it, it stands at the end of a blind way off another part of the floor.
                    if s.cache.is_empty() {
                        ways += 1;
                        let walk = m.distances(s.pos + ivec2(0, 1))[m.idx(s.pos - ivec2(0, 1))];
                        assert!(walk != i32::MAX && walk >= 16, "seed {seed}: it saves only {walk} steps");
                        continue;
                    }
                    caches += 1;
                    for &c in &s.cache {
                        assert_eq!(m.tile(c), Tile::Floor);
                        assert_eq!(reach[m.idx(c)], i32::MAX, "the cache is open to the level");
                        let held = g.items.iter().filter(|it| it.pos == c).count();
                        assert_eq!(held, 1, "seed {seed}: {held} things in the cache at {c}");
                        for d in DIRS8 {
                            let n = c + d;
                            assert!(
                                n == s.pos || s.cache.contains(&n) || m.tile(n) == Tile::Wall,
                                "seed {seed}: the cache opens on {n}"
                            );
                        }
                    }
                }
            }
        }
        let share = |n: i32| n as f32 / levels as f32;
        assert!((0.2..=0.6).contains(&share(caches)), "{:.2} of crypt levels have a cache", share(caches));
        assert!((1.0..=3.0).contains(&share(ways)), "{:.2} short ways a crypt level", share(ways));
    }

    #[test]
    fn three_blows_break_a_cracked_wall_and_open_the_cache() {
        let mut g = secret_level(true);
        let (at, from) = (g.map.secrets[0].pos, g.actors[0].pos);
        let cache = g.map.secrets[0].cache.clone();
        for blow in 1..=map::SECRET_BLOWS {
            assert_eq!(g.map.tile(at), Tile::Wall, "gone before blow {blow}");
            for _ in 0..(1.0 / DT) as usize {
                g.update(DT, &push(ivec2(0, -1)));
                let struck = g.map.secrets.first().map_or(map::SECRET_BLOWS, |s| s.hits);
                if struck == blow {
                    break;
                }
            }
            let hits = g.map.secrets.first().map_or(map::SECRET_BLOWS, |s| s.hits);
            assert_eq!(hits, blow);
            assert_eq!(g.actors[0].pos, from, "the lamplighter walked into the wall");
        }
        assert_eq!(g.map.tile(at), Tile::Floor);
        assert!(g.map.secrets.is_empty());
        let reach = g.map.distances(from);
        assert!(cache.iter().all(|&c| reach[g.map.idx(c)] != i32::MAX), "the cache is still sealed");
        assert!(cache.iter().all(|&c| g.items.iter().any(|it| it.pos == c)));
    }

    #[test]
    fn a_creature_thrown_at_a_cracked_wall_goes_through_and_opens_a_short_way() {
        let mut g = secret_level(false);
        let (at, below) = (g.map.secrets[0].pos, g.actors[0].pos);
        let far = at - ivec2(0, 1);
        let before = g.map.distances(below)[g.map.idx(far)];
        g.actors.push(Actor::new(Kind::Rat, below, 1));
        g.knock_back(1, ivec2(0, -1), 0.5);
        assert!(g.map.secrets.is_empty() && g.map.tile(at) == Tile::Floor, "the wall stands");
        assert_eq!(g.map.distances(below)[g.map.idx(far)], 2);
        assert!(before >= 16, "it was {before} steps round");
    }

    #[test]
    fn a_cracked_wall_only_gives_to_blows_straight_on() {
        let mut g = secret_level(true);
        let (at, from) = (g.map.secrets[0].pos, g.actors[0].pos);
        // A step beside it, and a diagonal bump into it, leave it be.
        for dir in [ivec2(1, -1), ivec2(-1, -1)] {
            put_player(&mut g, from);
            g.update(DT, &push(dir));
        }
        assert_eq!(g.map.secrets.iter().find(|s| s.pos == at).map(|s| s.hits), Some(0));
    }

    #[test]
    fn closets_and_caches_hold_curios_never_twice_in_a_run() {
        let (mut closets, mut caches) = (0, 0);
        for seed in 0..60 {
            let mut g = Game::new(seed);
            let mut seen = Vec::new();
            for _ in 0..10 {
                g.descend();
                for it in &g.items {
                    let ItemKind::Curio(id) = it.kind else { continue };
                    assert!(id.curio().live, "{} turned up before it can work", id.curio().name);
                    assert!(!seen.contains(&id), "seed {seed}: {} twice", id.curio().name);
                    seen.push(id);
                    closets += g.map.in_closet(it.pos) as i32;
                    caches += g.map.secrets.iter().any(|s| s.cache.contains(&it.pos)) as i32;
                }
            }
        }
        assert!(closets >= 5 && caches >= 5, "{closets} in closets and {caches} in caches over 60 runs");
    }

    /// The curios and cracked walls of depths 1 to 5, for comparing dungeons.
    fn hideaways(g: &mut Game) -> Vec<String> {
        let mut out = Vec::new();
        for _ in 0..map::LAST_CRYPT {
            g.descend();
            let curios = g.items.iter().filter_map(|it| match it.kind {
                ItemKind::Curio(id) => Some(format!("{:?}@{}", id, it.pos)),
                _ => None,
            });
            out.extend(curios);
            out.extend(g.map.secrets.iter().map(|s| format!("wall@{}", s.pos)));
        }
        out
    }

    #[test]
    fn a_daily_descent_holds_the_same_curios_and_walls_for_everyone() {
        let day = Setup { daily: Some(20_732), vows: vec![], ..Default::default() };
        let mut a = Game::new(1);
        a.restart_with(class::DEFAULT, Setup { daily: day.daily, vows: vec![], ..Default::default() });
        let mut b = Game::new(2);
        b.restart_with(class::DEFAULT, day);
        // One who has already met every curio still finds them where they lie.
        b.curios_found = curio::ALL.iter().map(|c| c.id).collect();
        for _ in 0..40 {
            b.rng.next_u64();
        }
        let (a, b) = (hideaways(&mut a), hideaways(&mut b));
        assert!(a.iter().any(|h| h.starts_with("wall")) && a.iter().any(|h| !h.starts_with("wall")), "{a:?}");
        assert_eq!(a, b);
    }

    #[test]
    fn a_curio_already_carried_is_left_lying() {
        let (mut g, d) = curio_ahead(&[CurioId::CloversCollar], CurioId::CloversCollar);
        g.update(DT, &push(d));
        g.update(DT, &Input::default());
        assert_eq!(g.curios, [CurioId::CloversCollar]);
        assert_eq!(g.items.len(), 1);
        assert!(g.offer.is_none());
    }

    #[test]
    fn the_curio_pool_runs_dry_and_leaves_out_what_cannot_work_yet() {
        let mut g = Game::new(1);
        let mut rng = Rng::new(9);
        let live = curio::ALL.iter().filter(|c| c.live && c.unlocked_by.is_none()).count();
        // Long enough for the cursed ones to come up too.
        let rolled: Vec<CurioId> = (0..200).filter_map(|_| g.roll_curio(&mut rng)).collect();
        assert_eq!(rolled.len(), live);
        assert!((0..live).all(|i| !rolled[i + 1..].contains(&rolled[i])));
    }

    /// The lamplighter on a clear tile with a curio `d` tiles over, the pouch holding `held`.
    fn curio_ahead(held: &[CurioId], lying: CurioId) -> (Game, IVec2) {
        let mut g = Game::new(3);
        g.descend();
        g.actors.truncate(1);
        g.items.clear();
        let p = g.actors[0].pos;
        let d = DIRS8[..4].iter().copied().find(|&d| g.map.can_step(p, d)).expect("a way to step");
        g.curios = held.to_vec();
        g.items.push(Item { kind: ItemKind::Curio(lying), pos: p + d });
        (g, d)
    }

    #[test]
    fn a_curio_is_picked_up_while_there_is_room() {
        let (mut g, d) = curio_ahead(&[CurioId::CloversCollar], CurioId::PellsFleece);
        g.update(DT, &push(d));
        assert_eq!(g.curios, [CurioId::CloversCollar, CurioId::PellsFleece]);
        assert!(g.items.is_empty() && g.offer.is_none());
    }

    #[test]
    fn a_full_pouch_offers_a_swap_and_walking_away_declines() {
        let held = [CurioId::RatBoneCharm, CurioId::WardensKeys, CurioId::CloversCollar];
        let (mut g, d) = curio_ahead(&held, CurioId::PellsFleece);
        let start = g.actors[0].pos;
        g.update(DT, &push(d));
        g.update(DT, &Input::default());
        assert_eq!(g.curios, held, "taken with no room");
        assert_eq!(g.offer, Some(CurioId::PellsFleece));
        // Leaving the second behind takes the fleece and lays the keys where it lay.
        g.update(DT, &Input { pick: Some(1), ..Input::default() });
        assert_eq!(g.curios, [CurioId::RatBoneCharm, CurioId::PellsFleece, CurioId::CloversCollar]);
        assert_eq!(g.items.len(), 1);
        assert_eq!(g.items[0].kind, ItemKind::Curio(CurioId::WardensKeys));
        assert_eq!(g.offer, Some(CurioId::WardensKeys), "it can be swapped back while underfoot");
        // A pick with nothing underfoot does nothing; stepping off ends the offer.
        for _ in 0..60 {
            let back = if g.actors[0].pos == start { Input::default() } else { push(-d) };
            g.update(DT, &back);
        }
        assert_eq!(g.actors[0].pos, start);
        assert!(g.offer.is_none());
        g.update(DT, &Input { pick: Some(0), ..Input::default() });
        assert_eq!(g.curios[0], CurioId::RatBoneCharm);
    }

    /// Steps off and back on, by `d` and then `-d`.
    fn walk_one(g: &mut Game, d: IVec2) {
        let to = g.actors[0].pos + d;
        for _ in 0..60 {
            let input = if g.actors[0].pos == to { Input::default() } else { push(d) };
            g.update(DT, &input);
        }
        assert_eq!(g.actors[0].pos, to);
    }

    #[test]
    fn a_curio_put_down_stays_down_until_asked_for() {
        let (mut g, d) = curio_ahead(&[CurioId::CloversCollar], CurioId::PellsFleece);
        g.items.clear();
        // Off the ladder, where nothing can be put down.
        walk_one(&mut g, d);
        let d = -d;
        g.drop_curio(CurioId::CloversCollar);
        assert!(g.curios.is_empty());
        assert_eq!((g.items[0].kind, g.items[0].pos), (ItemKind::Curio(CurioId::CloversCollar), g.actors[0].pos));
        walk_one(&mut g, d);
        assert!(g.offer.is_none());
        walk_one(&mut g, -d);
        assert!(g.curios.is_empty(), "picked straight back up");
        assert_eq!(g.offer, Some(CurioId::CloversCollar));
        g.update(DT, &Input { descend: true, ..Input::default() });
        assert_eq!(g.curios, [CurioId::CloversCollar]);
        assert!(g.items.is_empty() && g.offer.is_none());
        // Putting down what isn't carried does nothing.
        g.drop_curio(CurioId::PellsFleece);
        assert!(g.items.is_empty());
    }

    #[test]
    fn a_curio_is_put_down_beside_what_already_lies_there() {
        let (mut g, _) = curio_ahead(&[CurioId::CloversCollar, CurioId::WickAsh], CurioId::PellsFleece);
        g.items.clear();
        g.drop_curio(CurioId::CloversCollar);
        g.drop_curio(CurioId::WickAsh);
        assert_eq!(g.items.len(), 2);
        assert_ne!(g.items[0].pos, g.items[1].pos);
    }

    #[test]
    fn a_cursed_curio_is_taken_only_by_choice_and_never_let_go() {
        let cursed = CurioId::GraveTallow;
        let (mut g, d) = curio_ahead(&[CurioId::CloversCollar], cursed);
        walk_one(&mut g, d);
        assert_eq!(g.curios, [CurioId::CloversCollar], "picked up without asking");
        assert_eq!(g.offer, Some(cursed));
        g.update(DT, &Input { descend: true, ..Input::default() });
        assert_eq!(g.curios, [CurioId::CloversCollar, cursed]);
        assert!(!g.can_drop(cursed) && g.can_drop(CurioId::CloversCollar));
        g.drop_curio(cursed);
        assert!(g.has_curio(cursed) && g.items.is_empty());
        // Nor can it be left behind for another, though what isn't cursed can.
        g.curios.push(CurioId::WickAsh);
        let pos = g.actors[0].pos;
        g.items.push(Item { kind: ItemKind::Curio(CurioId::PellsFleece), pos });
        g.update(DT, &Input { pick: Some(1), ..Input::default() });
        assert!(g.has_curio(cursed) && !g.has_curio(CurioId::PellsFleece));
        g.update(DT, &Input { pick: Some(0), ..Input::default() });
        assert_eq!(g.curios, [CurioId::PellsFleece, cursed, CurioId::WickAsh]);
    }

    #[test]
    fn cursed_curios_turn_up_seldom_and_hask_never_pays_in_them() {
        let mut cursed = 0;
        for seed in 0..1000 {
            let mut g = Game::new(seed);
            cursed += i32::from(g.roll_curio(&mut Rng::new(seed)).expect("a full pool").cursed());
        }
        assert!((80..=230).contains(&cursed), "{cursed} in 1000");
        for seed in 0..60 {
            let mut g = Game::new(seed);
            g.hand_over_curio(seed as i32);
            assert!(!g.curios[0].cursed());
        }
    }

    #[test]
    fn known_curios_are_those_carried_seen_and_met_before() {
        let (mut g, d) = curio_ahead(&[CurioId::CloversCollar], CurioId::GraveTallow);
        g.records.note_curio(CurioId::WickAsh);
        let list = |g: &Game| g.known_curios();
        assert_eq!(list(&g), [(CurioId::CloversCollar, Whereabouts::Carried), (CurioId::WickAsh, Whereabouts::Known)]);
        g.update(DT, &Input::default());
        assert!(list(&g).contains(&(CurioId::GraveTallow, Whereabouts::Lying(1))), "seen from a step away");
        assert!(g.records.has_curio(CurioId::GraveTallow));
        // Still known where it lies from another level, and one left in town is kept there.
        g.descend();
        assert!(list(&g).contains(&(CurioId::GraveTallow, Whereabouts::Lying(1))));
        g.enter_level(0, Arrival::Rope);
        g.drop_curio(CurioId::CloversCollar);
        assert!(list(&g).contains(&(CurioId::CloversCollar, Whereabouts::Lying(0))));
        g.enter_level(1, Arrival::Ladder);
        assert!(list(&g).contains(&(CurioId::CloversCollar, Whereabouts::Lying(0))));
        let g: Game = serde_json::from_str(&serde_json::to_string(&g).unwrap()).unwrap();
        let mut g = g;
        g.enter_level(0, Arrival::Rope);
        assert!(g.items.iter().any(|it| it.kind == ItemKind::Curio(CurioId::CloversCollar)));
        let _ = d;
    }

    #[test]
    fn an_unseen_curio_of_an_earlier_run_does_not_give_away_where_it_lies() {
        let (mut g, _) = curio_ahead(&[], CurioId::WickAsh);
        g.records.note_curio(CurioId::WickAsh);
        g.curios_seen.clear();
        assert_eq!(g.known_curios(), [(CurioId::WickAsh, Whereabouts::Known)]);
    }

    #[test]
    fn the_whetstone_sharpens_blows_both_ways() {
        let blow = |held: bool, a: usize, t: usize| {
            let mut total = 0;
            for seed in 0..40 {
                let mut g = duel(Kind::Goblin, 1);
                g.rng = Rng::new(seed);
                g.curios = if held { vec![CurioId::HeadsmansWhetstone] } else { Vec::new() };
                g.actors[0].hp = 500;
                g.actors[1].hp = 500;
                g.attack(a, t);
                total += 500 - g.actors[t].hp;
            }
            total as f32
        };
        for (a, t, least, most) in [(0, 1, 1.45, 1.75), (1, 0, 1.2, 1.5)] {
            let ratio = blow(true, a, t) / blow(false, a, t);
            assert!((least..=most).contains(&ratio), "{a} on {t}: {ratio}");
        }
    }

    #[test]
    fn grave_tallow_feeds_on_kills_and_sours_potions() {
        let drink = |held: bool| {
            let mut g = duel(Kind::Rat, 1);
            g.curios = if held { vec![CurioId::GraveTallow] } else { Vec::new() };
            g.actors[0].max_hp = 60;
            g.actors[0].hp = 10;
            g.finish_drink();
            let drunk = g.actors[0].hp - 10;
            g.kill(1);
            (drunk, g.actors[0].hp - 10 - drunk)
        };
        let ((plain, none), (sour, fed)) = (drink(false), drink(true));
        assert_eq!((none, fed), (0, TALLOW_KILL_HEAL));
        assert_eq!(sour, plain / 2);
    }

    #[test]
    fn the_cracked_lens_hurries_the_flare_and_draws_the_eye() {
        let mut g = duel(Kind::Slime, 1);
        g.curios = vec![CurioId::CrackedLens];
        g.flare();
        assert_eq!(g.flare_ready, FLARE_COOLDOWN * LENS_FLARE);
        assert_eq!(g.flare_cooldown(), 1.0);
        let noticed = |held: bool| {
            let sight = Kind::Slime.stats().sight;
            assert!(sight + 2 <= FOV_RADIUS);
            let mut g = duel(Kind::Slime, sight + 2);
            g.curios = if held { vec![CurioId::CrackedLens] } else { Vec::new() };
            g.actors[1].alert = false;
            g.update(DT, &Input::default());
            g.actors[1].alert
        };
        assert!(noticed(true) && !noticed(false));
    }

    #[test]
    fn the_rat_bone_charm_keeps_rats_at_a_distance() {
        let nearest = |charm: bool| {
            let mut g = duel(Kind::Rat, 4);
            g.curios = if charm { vec![CurioId::RatBoneCharm] } else { Vec::new() };
            g.actors[1].alert = true;
            let mut near = i32::MAX;
            for _ in 0..(2.0 / DT) as usize {
                g.update(DT, &Input::default());
                near = near.min((g.actors[1].pos - g.actors[0].pos).abs().max_element());
            }
            near
        };
        assert_eq!(nearest(false), 1, "a rat should close in");
        assert!(nearest(true) >= 3, "a rat came within {} with the charm", nearest(true));
    }

    #[test]
    fn a_cornered_rat_fights_on_despite_the_charm() {
        let mut g = duel(Kind::Rat, 1);
        g.curios = vec![CurioId::RatBoneCharm];
        let p = g.actors[0].pos;
        let d = DIRS8[..4].iter().copied().find(|&d| g.map.can_step(p, d)).expect("a way to step");
        let rat = p + d;
        g.actors[1].pos = rat;
        // Wall the rat in on every side but the lamplighter's.
        for d in DIRS8 {
            if rat + d != p {
                g.map.set(rat + d, Tile::Wall);
            }
        }
        g.actors[1].alert = true;
        let hp = g.actors[0].hp;
        for _ in 0..(3.0 / DT) as usize {
            g.update(DT, &Input::default());
        }
        assert!(g.actors[0].hp < hp, "a cornered rat should bite");
    }

    #[test]
    fn clovers_collar_shortens_how_far_monsters_notice() {
        let mut g = Game::new(11);
        g.descend();
        g.actors.truncate(1);
        let (p, sight) = (g.actors[0].pos, Kind::Rat.stats().sight);
        let spot = |g: &Game, d: i32| {
            (0..g.map.tiles.len()).map(|i| g.map.pos(i)).find(|&q| {
                g.map.visible[g.map.idx(q)] && g.map.tile(q) == Tile::Floor && (q - p).abs().max_element() == d
            })
        };
        let (far, near) = (spot(&g, sight - 1).expect("a far tile"), spot(&g, sight - 2).expect("a near tile"));
        let noticed = |collar: bool, at: IVec2| {
            let mut g = Game::new(11);
            g.descend();
            g.actors.truncate(1);
            g.curios = if collar { vec![CurioId::CloversCollar] } else { Vec::new() };
            g.actors.push(Actor::new(Kind::Rat, at, 1));
            g.update(DT, &Input::default());
            g.actors[1].alert
        };
        assert!(noticed(false, far), "a rat should notice at the edge of its sight");
        assert!(!noticed(true, far), "the collar should hide you there");
        assert!(noticed(true, near), "but not from two tiles nearer");
    }

    #[test]
    fn the_wardens_keys_slow_a_closet_pack_to_stir() {
        let stirred = |keys: bool, secs: f32| {
            let mut g = Game::new(7);
            g.peek_into_closet();
            // Only the pack: nothing else on the floor is to end the wait.
            g.actors.retain(|a| a.kind == Kind::Player || a.closet.is_some());
            g.curios = if keys { vec![CurioId::WardensKeys] } else { Vec::new() };
            for _ in 0..(secs / DT) as usize {
                g.update(DT, &Input::default());
            }
            g.actors.iter().skip(1).any(|a| a.alert && a.closet.is_some())
        };
        assert!(stirred(false, 0.5), "a pack should wake at once without the keys");
        assert!(!stirred(true, 2.0), "the keys should hold the pack still");
        assert!(stirred(true, 4.0), "but not for ever");
    }

    #[test]
    fn pells_fleece_spares_a_killing_blow_once_on_each_level() {
        let mut g = duel(Kind::Goblin, 1);
        g.curios = vec![CurioId::PellsFleece];
        g.actors[0].hp = 1;
        g.attack(1, 0);
        assert!(!g.dead && g.actors[0].hp == 1, "the fleece should have held");
        assert!(g.has_curio(CurioId::PellsFleece) && !g.fleece_ready());
        g.attack(1, 0);
        assert!(g.dead, "only once on a level");
        // A fresh level, a fresh blow.
        let mut g = duel(Kind::Goblin, 1);
        g.curios = vec![CurioId::PellsFleece];
        g.actors[0].hp = 1;
        g.attack(1, 0);
        g.descend();
        assert!(g.fleece_ready());
    }

    #[test]
    fn without_the_fleece_a_killing_blow_kills() {
        let mut g = duel(Kind::Goblin, 1);
        g.actors[0].hp = 1;
        g.attack(1, 0);
        assert!(g.dead);
    }

    /// Asks Captain Hask for work, as the conversation does, and says what he answered.
    fn ask_hask(g: &mut Game) -> String {
        let hask = g.npcs.iter().position(|n| n.person().name == "Captain Hask").unwrap();
        g.talk_to(hask);
        let ask = g.talk.as_ref().unwrap().choices().iter().position(|c| c.goto == Goto::Bounty).expect("a way to ask");
        g.talk_choose(ask);
        g.talk.as_ref().unwrap().text(g.deepest)
    }

    #[test]
    fn hask_offers_a_dry_trip_to_a_first_timer() {
        let mut g = Game::new(5);
        assert!(g.bounty.is_none());
        let said = ask_hask(&mut g);
        assert!(said.contains("depth 2") && said.contains("potion"), "{said}");
        let b = g.bounty.unwrap();
        assert_eq!((b.task, b.stage), (Task::NoDrink { depth: 2 }, Stage::Offered));
        // Asking again offers the same job rather than rolling another.
        ask_hask(&mut g);
        assert_eq!(g.bounty, Some(b));
    }

    #[test]
    fn a_trip_without_potions_pays_on_return() {
        let mut g = Game::new(5);
        ask_hask(&mut g);
        g.talk_choose(0); // "I'll take it."
        assert_eq!(g.bounty.unwrap().stage, Stage::Taken);
        let gold = g.gold;
        g.descend();
        g.descend();
        g.update(DT, &Input::default());
        assert!(g.bounty.unwrap().reached);
        g.ascend();
        g.ascend();
        assert_eq!((g.depth, g.bounty.unwrap().stage), (0, Stage::Done));
        // Hask pays when asked, and then has another job.
        let said = ask_hask(&mut g);
        assert!(said.contains("gold"), "{said}");
        g.talk_choose(0); // "Thank you, Captain."
        assert_eq!(g.gold, gold + Task::NoDrink { depth: 2 }.reward());
        assert!(g.bounty.is_some_and(|b| b.stage == Stage::Offered));
    }

    #[test]
    fn coming_back_early_does_not_count() {
        let mut g = Game::new(5);
        ask_hask(&mut g);
        g.talk_choose(0);
        g.descend();
        g.update(DT, &Input::default());
        g.ascend();
        assert_eq!(g.bounty.unwrap().stage, Stage::Taken);
        assert!(!g.bounty.unwrap().reached);
    }

    #[test]
    fn drinking_below_forfeits_a_dry_trip() {
        let mut g = Game::new(5);
        ask_hask(&mut g);
        g.talk_choose(0);
        g.descend();
        g.actors[0].hp = 1;
        g.quaff();
        assert!(g.bounty.is_none());
        // Having been to depth 2 first would not have saved it.
        g.potions = 1;
        g.drinking = 0.0;
        g.actors[0].hp = 1;
        g.quaff();
        assert!(g.bounty.is_none());
    }

    #[test]
    fn a_drink_in_town_before_setting_out_is_fine() {
        let mut g = Game::new(5);
        ask_hask(&mut g);
        g.talk_choose(0);
        g.end_talk();
        g.actors[0].hp = 1;
        g.quaff();
        assert_eq!(g.bounty.unwrap().stage, Stage::Taken);
    }

    /// A game back in town having been down to a depth-1 level with a closet: every one has, for
    /// the Undercroft's larder.
    fn town_after_a_closet_with(seed: u64) -> Game {
        let mut g = Game::new(seed);
        g.descend();
        assert!(!g.map.closets.is_empty(), "no closet on depth 1");
        g.ascend();
        g
    }

    fn town_after_a_closet() -> Game {
        town_after_a_closet_with(0)
    }

    #[test]
    fn hask_posts_a_closet_left_with_its_pack_in_it() {
        // Hask picks among the closets and the cold braziers at random, so look for a seed where he picks a closet.
        let (mut g, said) = (0..100)
            .find_map(|seed| {
                let mut g = town_after_a_closet_with(seed);
                g.potions = 0;
                let said = ask_hask(&mut g);
                said.contains("closet on depth 1").then_some((g, said))
            })
            .expect("Hask never posted a closet in 100 seeds");
        assert!(said.contains("closet on depth 1"), "{said}");
        let Task::ClearCloset { depth, closet } = g.bounty.unwrap().task else { panic!("not a closet job") };
        assert!(depth == 1 && (closet as usize) < g.levels[&1].map.closets.len());
        g.talk_choose(0);
        let gold = g.gold;
        // Down again, and the pack is put down one by one; the last is what counts.
        g.descend();
        let pack: Vec<usize> = (1..g.actors.len()).filter(|&i| g.actors[i].closet == Some(closet as usize)).collect();
        assert!(pack.len() >= 3);
        for &i in &pack[..pack.len() - 1] {
            g.actors[i].alive = false;
        }
        g.update(DT, &Input::default());
        assert_eq!(g.bounty.unwrap().stage, Stage::Taken);
        let last = g.actors.iter().position(|a| a.closet == Some(closet as usize)).expect("one left");
        g.actors[last].alive = false;
        g.update(DT, &Input::default());
        assert_eq!(g.bounty.unwrap().stage, Stage::Done);
        g.ascend();
        ask_hask(&mut g);
        g.talk_choose(0);
        assert_eq!(g.gold, gold + Task::ClearCloset { depth, closet }.reward());
    }

    #[test]
    fn hask_never_sends_the_lamplighter_back_up() {
        // Closets and braziers wait on depth 1, but the lamplighter has since been to depth 2: no backfill.
        for seed in 0..40 {
            let mut g = town_after_a_closet_with(seed);
            g.deepest = 2;
            g.potions = 0;
            let said = ask_hask(&mut g);
            assert!(g.bounty.is_none(), "seed {seed}: {said}");
            // With potions in hand the only offer is a trip below the deepest floor.
            g.potions = 1;
            ask_hask(&mut g);
            assert_eq!(g.bounty.unwrap().task, Task::NoDrink { depth: 3 }, "seed {seed}");
        }
    }

    #[test]
    fn a_trip_goes_below_the_deepest_floor_even_past_the_warden() {
        let mut g = Game::new(5);
        g.deepest = 7;
        ask_hask(&mut g);
        assert_eq!(g.bounty.unwrap().task, Task::NoDrink { depth: 8 });
        let mut g = Game::new(5);
        g.deepest = QUEST.boss.depth - 1;
        ask_hask(&mut g);
        assert_eq!(g.bounty.unwrap().task, Task::NoDrink { depth: QUEST.boss.depth });
    }

    #[test]
    fn a_closet_already_emptied_is_not_posted() {
        let mut g = town_after_a_closet();
        g.potions = 0;
        g.levels.get_mut(&1).unwrap().monsters.retain(|a| a.closet.is_none());
        let level = g.levels.get_mut(&1).unwrap();
        for b in level.map.braziers.clone() {
            level.map.set_decor(b, map::Decor::BrazierLit);
        }
        let said = ask_hask(&mut g);
        assert!(said.contains("Nothing to post"), "{said}");
        assert!(g.bounty.is_none());
    }

    #[test]
    fn an_offer_not_taken_lapses_on_the_next_visit() {
        let mut g = Game::new(5);
        ask_hask(&mut g);
        g.end_talk();
        g.descend();
        g.ascend();
        assert!(g.bounty.is_none());
    }

    #[test]
    fn bounties_survive_a_save_and_old_saves_still_load() {
        let mut g = Game::new(5);
        ask_hask(&mut g);
        g.talk_choose(0);
        g.end_talk();
        let g2 = crate::save::from_json(&crate::save::to_json(&g)).expect("loads");
        assert_eq!(g2.bounty, g.bounty);
        // A save from before bounties has neither the bounty nor closet tags.
        let mut json: serde_json::Value = serde_json::from_str(&crate::save::to_json(&g)).unwrap();
        let game = json["game"].as_object_mut().unwrap();
        game.remove("bounty");
        game["actors"][0].as_object_mut().unwrap().remove("closet");
        let old = crate::save::from_json(&json.to_string()).expect("an old save loads");
        assert!(old.bounty.is_none());
    }

    #[test]
    fn kills_are_written_into_edrics_records() {
        let mut g = duel(Kind::Rat, 1);
        g.actors[1].hp = 1;
        g.actors[1].cooldown = 100.0;
        let dir = g.actors[1].pos - g.actors[0].pos;
        g.update(DT, &Input { dir, ..Default::default() });
        assert_eq!(g.records.kills_of("rat"), 1);
        assert!(g.messages.iter().any(|m| m.text.contains("new entry in Edric's records")));
        assert!(g.records.take_dirty(), "and the main loop is told to write them");
        // The tenth and hundredth kill each say what they opened.
        g.records.kills.insert("rat".into(), lore::KILLS_FOR_NUMBERS - 1);
        g.note_kill(Kind::Rat);
        assert!(g.messages.last().is_some_and(|m| m.text.contains("numbers")));
        g.records.kills.insert("rat".into(), lore::KILLS_FOR_NOTE - 1);
        g.note_kill(Kind::Rat);
        assert!(g.messages.last().is_some_and(|m| m.text.contains("further line")));
    }

    #[test]
    fn the_records_outlast_a_run() {
        let mut g = Game::new(3);
        g.records.note_kill("slime");
        g.records.add_page("lower-store");
        g.restart();
        assert_eq!((g.records.kills_of("slime"), g.records.has_page("lower-store")), (1, true));
        g.restart_with(class::DEFAULT, Setup::default());
        assert_eq!(g.records.kills_of("slime"), 1);
        // They aren't part of a run's save: the file of their own holds them.
        let saved = crate::save::from_json(&crate::save::to_json(&g)).expect("loads");
        assert_eq!(saved.records.kills_of("slime"), 0);
    }

    /// The first level at or below `depth` that has a torn page in it, over a few seeds.
    fn level_with_page(records: &Records) -> Option<Game> {
        (1..40u64).find_map(|seed| {
            let mut g = Game::new(seed);
            g.records = records.clone();
            while g.depth < map::LAST_CRYPT {
                g.descend();
                if g.items.iter().any(|it| it.kind == ItemKind::Page) {
                    return Some(g);
                }
            }
            None
        })
    }

    #[test]
    fn a_torn_page_waits_in_the_middle_of_a_shrine() {
        let g = level_with_page(&Records::default()).expect("some crypt level holds a page");
        let at = g.items.iter().find(|it| it.kind == ItemKind::Page).expect("a page").pos;
        let shrines = g.map.shrine_rooms();
        assert!(shrines.iter().any(|&(min, size)| min + size / 2 == at), "{at} is in no shrine's middle");
        assert!(g.depth <= map::LAST_CRYPT);
    }

    #[test]
    fn picking_up_a_page_copies_it_into_the_records_once() {
        let mut g = level_with_page(&Records::default()).expect("a page");
        let at = g.items.iter().find(|it| it.kind == ItemKind::Page).expect("a page").pos;
        let depth = g.depth;
        g.actors[0].pos = at;
        g.on_player_moved();
        assert_eq!(g.records.pages.len(), 1);
        assert!(!g.items.iter().any(|it| it.pos == at && it.kind == ItemKind::Page), "the page is taken");
        assert!(g.messages.last().is_some_and(|m| m.text.contains("Edric's records")));
        let first: Vec<_> = g.records.pages.iter().cloned().collect();
        // Another page found on the same depth is a different one.
        g.items.push(Item { kind: ItemKind::Page, pos: at });
        g.on_player_moved();
        assert_eq!(g.records.pages.len(), 2, "depth {depth} gave a second page");
        assert!(first.iter().all(|id| g.records.has_page(id)));
    }

    #[test]
    fn a_page_found_after_all_are_found_is_faded() {
        let mut all = Records::default();
        for p in lore::TORN_PAGES {
            all.add_page(p.id);
        }
        all.take_dirty();
        let mut g = Game::new(5);
        g.records = all;
        g.items.push(Item { kind: ItemKind::Page, pos: g.actors[0].pos });
        g.on_player_moved();
        assert!(g.messages.last().is_some_and(|m| m.text.contains("faded")));
        assert!(!g.records.take_dirty(), "and nothing is written");
    }

    #[test]
    fn a_daily_descent_holds_the_same_pages_for_everyone() {
        let day = Setup { daily: Some(20_731), vows: vec![], ..Default::default() };
        let mut a = Game::new(1);
        a.restart_with(class::DEFAULT, day.clone());
        let mut b = Game::new(2);
        b.restart_with(class::DEFAULT, day);
        // One of them has found every page already.
        for p in lore::TORN_PAGES {
            b.records.add_page(p.id);
        }
        let pages = |g: &Game| -> Vec<IVec2> {
            g.items.iter().filter(|it| it.kind == ItemKind::Page).map(|it| it.pos).collect()
        };
        let mut found = 0;
        for _ in 0..map::LAST_CRYPT {
            a.descend();
            b.descend();
            assert_eq!(pages(&a), pages(&b), "depth {} differs", a.depth);
            found += pages(&a).len();
        }
        assert!(found > 0, "that day's crypts hold a page somewhere");
    }

    #[test]
    fn laying_pages_leaves_the_levels_as_they_were() {
        // The page rolls its own dice, so monsters and loot come out the same without it.
        let mut with = Game::new(9);
        with.descend();
        let mut without = Game::new(9);
        without.records = {
            let mut r = Records::default();
            for p in lore::TORN_PAGES {
                r.add_page(p.id);
            }
            r
        };
        without.descend();
        let seen = |g: &Game| {
            let mut v: Vec<_> = g.actors.iter().map(|a| (a.pos.x, a.pos.y)).collect();
            v.extend(g.items.iter().filter(|it| it.kind != ItemKind::Page).map(|it| (it.pos.x, it.pos.y)));
            v
        };
        assert_eq!(seen(&with), seen(&without));
    }

    fn raised(g: &Game, e: Event) -> bool {
        g.events.contains(&e)
    }

    #[test]
    fn a_wind_up_and_a_whiff_raise_their_hints() {
        let mut g = duel(Kind::Skeleton, 1);
        g.actors[1].alert = true;
        g.actors[1].cooldown = 0.0;
        g.update(DT, &Input::default());
        assert!(raised(&g, Event::Hint(Hint::WindUp)));
        assert!(!raised(&g, Event::Hint(Hint::Opening)), "nothing has missed yet");

        let p = g.actors[0].pos;
        let away = DIRS8.into_iter().find(|&d| g.map.can_step(p, d) && g.occupant(p + d).is_none()).unwrap();
        g.update(DT, &Input { dir: away, ..Default::default() });
        for _ in 0..(Kind::Skeleton.stats().windup / DT) as usize + 2 {
            g.update(DT, &Input::default());
        }
        assert!(raised(&g, Event::Hint(Hint::Opening)), "the dodged blow whiffed");
    }

    #[test]
    fn low_health_with_a_potion_raises_the_faint_hint() {
        let mut g = duel(Kind::Skeleton, 1);
        g.actors[0].hp = g.actors[0].max_hp / 3 + 8;
        g.potions = 0;
        g.attack(1, 0);
        assert!(g.actors[0].hp > 0 && !raised(&g, Event::Hint(Hint::Faint)), "no potion to suggest");
        g.potions = 1;
        g.actors[0].hp = g.actors[0].max_hp / 3 + 1;
        g.attack(1, 0);
        assert!(g.actors[0].hp > 0);
        assert!(raised(&g, Event::Hint(Hint::Faint)));
    }

    #[test]
    fn heaving_a_door_open_raises_the_door_hint() {
        let (mut g, door, outside, _) = door_level();
        put_player(&mut g, outside);
        g.events.clear();
        g.update(DT, &Input { dir: door - outside, ..Default::default() });
        assert!(raised(&g, Event::Hint(Hint::Door)));
    }

    #[test]
    fn being_struck_is_counted() {
        let mut g = duel(Kind::Goblin, 1);
        g.attack(1, 0);
        g.attack(1, 0);
        assert_eq!(g.hits_taken, 2);
        g.attack(0, 1);
        assert_eq!(g.hits_taken, 2, "blows the player lands don't count");
    }

    /// A game three levels down, on the first seed whose level there has a monster closet.
    fn game_with_closet() -> Game {
        (0..200)
            .map(|seed| {
                let mut g = Game::new(seed);
                for _ in 0..3 {
                    g.descend();
                }
                g
            })
            .find(|g| !g.map.closets.is_empty())
            .expect("some seed has a closet on depth 3")
    }

    #[test]
    fn a_closet_pack_remembers_its_closet() {
        let g = game_with_closet();
        for (n, &(min, size)) in g.map.closets.iter().enumerate() {
            let inside = |p: IVec2| p.cmpge(min).all() && p.cmplt(min + size).all();
            for a in g.actors.iter().skip(1).filter(|a| inside(a.pos)) {
                assert_eq!(a.closet, Some(n), "a pack member forgot its closet");
            }
        }
        assert!(g.actors.iter().skip(1).any(|a| a.closet.is_some()), "no closet pack on depth 3");
    }

    /// The first closet's pack on a level a few below, and its length.
    fn closet_pack() -> (Game, Vec<usize>) {
        let g = game_with_closet();
        let pack: Vec<usize> = (1..g.actors.len()).filter(|&i| g.actors[i].closet == Some(0)).collect();
        assert!(pack.len() >= 3, "a pack of {}", pack.len());
        (g, pack)
    }

    #[test]
    fn clearing_a_closet_unharmed_is_a_feat() {
        let (mut g, pack) = closet_pack();
        g.events.clear();
        for &i in &pack {
            // The fight is joined by rousing or striking the pack.
            g.begin_closet_fight(i);
        }
        for &i in &pack[..pack.len() - 1] {
            g.kill(i);
            assert!(!raised(&g, Event::Feat(Feat::CleanDoorway)), "the pack isn't cleared yet");
        }
        g.kill(*pack.last().unwrap());
        assert!(raised(&g, Event::Feat(Feat::CleanDoorway)));
    }

    #[test]
    fn a_blow_taken_in_the_fight_spoils_the_feat() {
        let (mut g, pack) = closet_pack();
        g.events.clear();
        g.begin_closet_fight(pack[0]);
        g.hits_taken += 1;
        for &i in &pack {
            g.kill(i);
        }
        assert!(!raised(&g, Event::Feat(Feat::CleanDoorway)));
    }

    #[test]
    fn a_blow_taken_before_the_fight_doesnt_spoil_it() {
        let (mut g, pack) = closet_pack();
        g.events.clear();
        g.hits_taken = 3;
        g.begin_closet_fight(pack[0]);
        for &i in &pack {
            g.kill(i);
        }
        assert!(raised(&g, Event::Feat(Feat::CleanDoorway)));
    }

    #[test]
    fn rousing_a_closet_pack_raises_the_closet_hint_and_starts_the_fight() {
        let (mut g, pack) = closet_pack();
        g.events.clear();
        // Standing beside a member of the pack, in its sight, rouses it.
        let at = g.actors[pack[0]].pos;
        let beside = DIRS8
            .into_iter()
            .map(|d| at + d)
            .find(|&p| g.map.tile(p).walkable() && g.occupant(p).is_none())
            .expect("room beside the pack");
        g.arrive(beside);
        g.update(DT, &Input::default());
        assert!(g.actors[pack[0]].alert, "the pack member didn't notice");
        assert!(raised(&g, Event::Hint(Hint::Closet)));
        assert!(g.closet_fights.contains_key(&(g.depth * 1000)), "the fight wasn't noted");
    }

    #[test]
    fn ringing_the_bell_in_plain_cloth_is_a_feat() {
        let pull = Input { descend: true, ..Default::default() };
        for (armor, feat) in [(0, true), (1, false)] {
            let mut g = Game::new(3);
            g.armor = armor;
            g.climb_tower();
            g.actors[0].pos = g.map.bell;
            g.milestones.push(Milestone::BellClapperFound);
            g.update(DT, &pull);
            assert!(g.has(Milestone::BellRung));
            assert_eq!(raised(&g, Event::Feat(Feat::PlainCloth)), feat, "armour tier {armor}");
        }
    }

    #[test]
    fn reaching_depth_ten_without_a_potion_is_a_feat() {
        let mut g = Game::new(2);
        g.enter_level(notebook::DRY_DESCENT_DEPTH - 1, Arrival::Ladder);
        assert!(!raised(&g, Event::Feat(Feat::DryDescent)), "one level short");
        g.enter_level(notebook::DRY_DESCENT_DEPTH, Arrival::Ladder);
        assert!(raised(&g, Event::Feat(Feat::DryDescent)));

        // A potion drunk along the way spoils it, for the rest of the run.
        let mut g = Game::new(2);
        g.potions = 1;
        g.actors[0].hp = 1;
        g.update(DT, &Input { quaff: true, ..Default::default() });
        assert_eq!(g.potions_drunk, 1);
        g.enter_level(notebook::DRY_DESCENT_DEPTH, Arrival::Ladder);
        assert!(!raised(&g, Event::Feat(Feat::DryDescent)));
    }

    #[test]
    fn a_run_saved_before_these_counters_still_loads() {
        let g = Game::new(6);
        let mut json: serde_json::Value = serde_json::from_str(&crate::save::to_json(&g)).unwrap();
        let game = json["game"].as_object_mut().unwrap();
        for key in ["potions_drunk", "hits_taken", "closet_fights"] {
            assert!(game.remove(key).is_some(), "{key} wasn't saved");
        }
        for a in game["actors"].as_array_mut().unwrap() {
            a.as_object_mut().unwrap().remove("closet");
        }
        let back = crate::save::from_json(&json.to_string()).expect("an older save loads");
        assert_eq!((back.potions_drunk, back.hits_taken), (0, 0));
    }

    #[test]
    fn showing_a_hint_or_feat_puts_up_a_toast_and_a_log_line() {
        let mut g = Game::new(1);
        g.show_hint("Step aside.");
        assert_eq!(g.toast.as_ref().map(|t| t.text.as_str()), Some("Step aside."));
        assert!(g.toast.as_ref().unwrap().title.is_none());
        assert!(g.messages.iter().any(|m| m.text == "Step aside."));
        g.show_feat(Feat::DryDescent);
        let t = g.toast.as_ref().unwrap();
        assert!(t.title.is_some() && t.text.contains("Dry Descent"));
        assert!(g.messages.iter().any(|m| m.text.contains("Dry Descent")));
    }

    // ---------------------------------------------------------------- vows, daily descents, history

    /// A run under `vows`, started as the class's default.
    fn sworn(seed: u64, vows: &[Vow]) -> Game {
        let mut g = Game::new(seed);
        g.restart_with(class::DEFAULT, Setup { daily: None, vows: vows.to_vec(), ..Default::default() });
        g
    }

    /// What a level holds, for comparing two runs' dungeons.
    fn layout(g: &Game) -> (Vec<Tile>, Vec<(Kind, IVec2)>, Vec<IVec2>) {
        let monsters = g.actors[1..].iter().map(|a| (a.kind, a.pos)).collect();
        (g.map.tiles.clone(), monsters, g.items.iter().map(|i| i.pos).collect())
    }

    /// A daily descent's levels come from the day alone: fights and footsteps that have
    /// used up the dice, or the order levels are reached in, change nothing.
    #[test]
    fn a_daily_descent_is_the_same_dungeon_for_everyone() {
        let day = 20_731;
        let mut a = Game::new(1);
        a.restart_with(class::DEFAULT, Setup { daily: Some(day), vows: vec![], ..Default::default() });
        let mut b = Game::new(2);
        b.restart_with(class::DEFAULT, Setup { daily: Some(day), vows: vec![], ..Default::default() });
        for _ in 0..50 {
            b.rng.next_u64();
        }
        b.descend();
        b.ascend();
        for depth in 1..=4 {
            a.descend();
            b.descend();
            assert_eq!(layout(&a), layout(&b), "depth {depth} differs between two runs of the same day");
        }
        let mut other = Game::new(3);
        other.restart_with(class::DEFAULT, Setup { daily: Some(day + 1), vows: vec![], ..Default::default() });
        other.descend();
        let mut first = Game::new(3);
        first.restart_with(class::DEFAULT, Setup { daily: Some(day), vows: vec![], ..Default::default() });
        first.descend();
        assert_ne!(layout(&first), layout(&other), "each day has its own dungeon");
    }

    /// An ordinary run is unchanged by the daily's rules: its dice keep shaping its levels.
    #[test]
    fn an_ordinary_run_still_lays_levels_from_the_dice() {
        let mut a = Game::new(9);
        let mut b = Game::new(9);
        b.rng.next_u64();
        a.descend();
        b.descend();
        assert_ne!(layout(&a), layout(&b));
    }

    #[test]
    fn a_daily_descent_keeps_its_dice_for_the_fight() {
        let mut a = Game::new(5);
        a.restart_with(class::DEFAULT, Setup { daily: Some(7), vows: vec![], ..Default::default() });
        let mut b = Game::new(6);
        b.restart_with(class::DEFAULT, Setup { daily: Some(7), vows: vec![], ..Default::default() });
        a.descend();
        b.descend();
        // The towns match (seeded from the day) and so does the rest of the run's seeding.
        assert_eq!(a.town_seed, b.town_seed);
        assert_eq!(a.rng.next_u64(), b.rng.next_u64(), "level generation left the run's dice as it found them");
    }

    #[test]
    fn the_dry_flask_closes_the_potion_shelf() {
        let mut g = sworn(3, &[Vow::DryFlask]);
        g.gold = 500;
        let potions = g.potions;
        assert_eq!(g.stock(Ware::Potion), Stock::Foresworn);
        assert!(g.buy(Ware::Potion).is_err());
        assert_eq!((g.gold, g.potions), (500, potions), "nothing changed hands");
        assert_eq!(g.stock(Ware::Gear(0)), Stock::Available, "gear is still for sale");
        assert!(g.messages.iter().any(|m| m.text == "You swear off Mara's potions."));

        let mut free = sworn(3, &[]);
        free.gold = 500;
        assert_eq!(free.stock(Ware::Potion), Stock::Available);
        assert!(free.buy(Ware::Potion).is_ok());
    }

    #[test]
    fn the_waking_chain_rouses_the_warden_at_once() {
        for seed in 0..4 {
            let mut g = sworn(seed, &[Vow::WakingChain]);
            for _ in 0..QUEST.boss.depth {
                g.descend();
            }
            let w = g.actors.iter().position(|a| a.kind == Kind::Warden).expect("the Warden is here");
            assert!(g.actors[w].alert, "seed {seed}: the Warden should be roused on arrival");
            // It leaves its post to hunt, and goes on hunting after a trip away and back.
            g.ascend();
            g.descend();
            let w = g.actors.iter().position(|a| a.kind == Kind::Warden).expect("the Warden is here");
            assert!(g.actors[w].alert, "seed {seed}: the Warden should be roused again");
        }
        let (g, w) = warden_level(0);
        assert!(!g.actors[w].alert, "without the vow the Warden keeps its post");
    }

    #[test]
    fn vows_and_the_daily_survive_a_save_and_a_restart() {
        let mut g = Game::new(8);
        g.restart_with(
            class::DEFAULT,
            Setup { daily: Some(77), vows: vec![Vow::DryFlask, Vow::WakingChain], ..Default::default() },
        );
        let loaded = crate::save::from_json(&crate::save::to_json(&g)).expect("loads");
        assert_eq!(loaded.vows, [Vow::DryFlask, Vow::WakingChain]);
        assert_eq!(loaded.daily, Some(77));
        // Dying and starting again keeps the vows, but the daily is a one-off.
        let mut again = loaded;
        again.restart();
        assert_eq!(again.vows, [Vow::DryFlask, Vow::WakingChain]);
        assert_eq!(again.daily, None);
        // A fresh run swears nothing unless told to.
        again.restart_with(class::DEFAULT, Setup::default());
        assert!(again.vows.is_empty());
    }

    /// Saves written before vows and the daily existed still load, with neither.
    #[test]
    fn older_saves_load_without_vows() {
        let json = crate::save::to_json(&Game::new(2));
        let mut value: serde_json::Value = serde_json::from_str(&json).expect("json");
        let game = value["game"].as_object_mut().expect("game");
        for key in ["vows", "daily", "slain_by"] {
            assert!(game.remove(key).is_some(), "{key} is saved");
        }
        let g = crate::save::from_json(&value.to_string()).expect("an old save loads");
        assert!(g.vows.is_empty() && g.daily.is_none() && g.slain_by.is_none());
    }

    #[test]
    fn a_death_names_what_dealt_the_blow_and_where() {
        let mut g = duel(Kind::Rat, 1);
        g.actors[0].hp = 1;
        assert_eq!(g.cause_of_death(), None, "still alive");
        g.attack(1, 0);
        assert!(g.dead);
        assert_eq!(g.cause_of_death().as_deref(), Some("Slain by a rat on depth 1"));
        let run = g.run_record(100);
        assert_eq!((run.day, run.depth, run.deepest, run.level), (100, 1, 1, 1));
        assert!(run.died && !run.daily && !run.bell && run.vows.is_empty());
        assert_eq!(run.class, class::DEFAULT.id);
        assert_eq!(run.killer.as_deref(), Some("a rat"));
    }

    #[test]
    fn deaths_read_with_the_right_article() {
        assert_eq!(Kind::Rat.named(), "a rat");
        assert_eq!(Kind::Skeleton.named(), "a skeleton");
        assert_eq!(Kind::Warden.named(), "the Warden");
    }

    #[test]
    fn a_runs_history_line_carries_its_vows_the_daily_and_the_bell() {
        let mut g = Game::new(1);
        g.restart_with(class::DEFAULT, Setup { daily: Some(5), vows: vec![Vow::WakingChain], ..Default::default() });
        g.milestones.push(Milestone::BellRung);
        g.time = 754.0;
        let run = g.run_record(5);
        assert_eq!(run.tags(), ["daily", "bell rung", "roused Warden"]);
        assert_eq!(profile::clock(run.time), "12:34");
        assert!(!run.died, "a run still going is recorded as given up");
        assert_eq!(run.cause(), "Abandoned in Hollowmere");
    }

    /// Decor in the town of a kind `f` accepts, anywhere.
    fn town_decor(g: &Game, f: impl Fn(map::Decor) -> bool) -> usize {
        g.map.decor.iter().filter(|&&d| f(d)).count()
    }

    /// How many lanterns stand along the north road.
    fn lantern_posts() -> usize {
        TOWN.fixtures.iter().filter(|f| f.by == Restoration::Lanterns).map(|f| f.at.len()).sum()
    }

    /// Decor inside the bell tower's walls.
    fn tower_decor(g: &Game, f: impl Fn(map::Decor) -> bool) -> usize {
        let (lo, hi) = (TOWN.tower.min, TOWN.tower.max);
        (lo.y..=hi.y).flat_map(|y| (lo.x..=hi.x).map(move |x| ivec2(x, y))).filter(|&p| f(g.map.decor(p))).count()
    }

    #[test]
    fn the_town_stands_in_ruin_until_it_is_given_to() {
        use map::Decor;
        let mut g = Game::new(5);
        let posts = lantern_posts();
        assert_eq!(town_decor(&g, |d| d == Decor::LanternCold), posts, "every lantern stands cold");
        assert_eq!(town_decor(&g, |d| d == Decor::WinchBroken), 1);
        assert_eq!(tower_decor(&g, |d| d == Decor::Rubble), 3, "planks choke the tower's foot");
        assert_eq!(town_decor(&g, |d| matches!(d, Decor::Banner | Decor::Steps)), 0);

        g.set_fund(Fund::complete());
        assert_eq!(town_decor(&g, |d| d == Decor::LanternLit), posts);
        assert_eq!(town_decor(&g, |d| d == Decor::WinchMended), 1);
        let banners = town_decor(&g, |d| d == Decor::Banner);
        assert!((3..=5).contains(&banners), "the abbey's banners hang again ({banners})");
        assert_eq!((town_decor(&g, |d| d == Decor::Steps), tower_decor(&g, |d| d == Decor::Rubble)), (1, 0));
        assert_eq!(town_decor(&g, |d| matches!(d, Decor::LanternCold | Decor::WinchBroken)), 0);
        assert_invariants(&g);

        // Each piece changes only its own part of the town.
        g.set_fund(Fund::from_names("winch"));
        assert_eq!(town_decor(&g, |d| d == Decor::WinchMended), 1);
        assert_eq!(town_decor(&g, |d| d == Decor::LanternCold), posts);
        assert_eq!(town_decor(&g, |d| d == Decor::Banner), 0);
        assert_eq!(tower_decor(&g, |d| d == Decor::Rubble), 3);
    }

    #[test]
    fn the_restored_town_is_as_open_as_the_ruined_one() {
        // The fixtures are decor: nothing is blocked, and everyone can still be reached.
        let mut counts = Vec::new();
        for fund in [Fund::default(), Fund::complete()] {
            let mut g = Game::new(5);
            g.set_fund(fund);
            let reach = g.map.distances(g.map.start);
            counts.push(reach.iter().filter(|&&d| d != i32::MAX).count());
            for n in &g.npcs {
                assert!(reach[g.map.idx(n.pos)] != i32::MAX, "{} can't be reached", n.person().name);
            }
        }
        assert_eq!(counts[0], counts[1], "restoring changed what can be walked to");
    }

    #[test]
    fn gold_given_goes_into_the_fund_and_finishes_the_work_at_its_cost() {
        let mut g = Game::new(5);
        g.gold = 100;
        let lanterns = Restoration::Lanterns;
        assert!(!g.restored(lanterns) && !g.fund_changed);
        assert!(g.donate(lanterns).is_ok());
        assert_eq!((g.gold, g.fund.given(lanterns)), (100 - restore::STEP, restore::STEP));
        assert!(g.fund_changed, "the profile is told");
        assert!(!g.restored(lanterns));
        assert_eq!(town_decor(&g, |d| d == map::Decor::LanternLit), 0, "not lit till paid for");
        while !g.restored(lanterns) {
            assert!(g.donate(lanterns).is_ok());
        }
        assert_eq!(g.gold, 100 - lanterns.cost());
        assert_eq!(town_decor(&g, |d| d == map::Decor::LanternLit), lantern_posts());
        assert!(g.donate(lanterns).is_err(), "nothing more to give to finished work");
        assert_eq!(g.gold, 100 - lanterns.cost(), "and nothing taken");
    }

    #[test]
    fn a_gift_is_what_the_purse_holds_and_never_more_than_the_work_needs() {
        let mut g = Game::new(5);
        g.gold = 7;
        assert!(g.donate(Restoration::Winch).is_ok());
        assert_eq!((g.gold, g.fund.given(Restoration::Winch)), (0, 7), "a short purse gives what it has");
        assert!(g.donate(Restoration::Winch).is_err(), "an empty one gives nothing");
        // The last gift is only what's left of the cost.
        g.fund = Fund::default();
        g.fund.give(Restoration::Winch, Restoration::Winch.cost() - 5);
        g.gold = 50;
        assert!(g.donate(Restoration::Winch).is_ok());
        assert_eq!(g.gold, 45);
        assert!(g.restored(Restoration::Winch));
    }

    #[test]
    fn what_the_town_is_given_outlives_the_run_but_not_through_the_save() {
        let mut g = Game::new(5);
        g.gold = 500;
        for r in [Restoration::Lanterns, Restoration::Banners] {
            while !g.restored(r) {
                g.donate(r).unwrap();
            }
        }
        // A new run, by death or by choice, finds the town as it was left.
        g.restart_with(class::DEFAULT, Setup::default());
        assert!(g.restored(Restoration::Lanterns) && g.restored(Restoration::Banners));
        assert!(!g.restored(Restoration::Winch));
        assert_eq!(g.gold, class::DEFAULT.start.gold, "the gold itself does not carry over");
        assert_eq!(town_decor(&g, |d| d == map::Decor::LanternLit), lantern_posts());
        // Back in town from below, it is still dressed.
        g.descend();
        g.climb_rope();
        let banners = town_decor(&g, |d| d == map::Decor::Banner);
        assert!((3..=5).contains(&banners), "{banners} banners");

        // The fund belongs to the profile: a saved run carries none of it, and is dressed from
        // whatever the profile holds when it is loaded.
        let json = crate::save::to_json(&g);
        let mut loaded = crate::save::from_json(&json).expect("loads");
        assert_eq!(loaded.fund.restored_count(), 0);
        loaded.set_fund(g.fund.clone());
        assert_eq!(town_decor(&loaded, |d| d == map::Decor::Banner), banners);
    }

    #[test]
    fn the_fund_dresses_the_town_below_the_belfry_too() {
        let mut g = Game::new(5);
        g.climb_tower();
        g.set_fund(Fund::complete());
        g.leave_belfry();
        assert!(town_decor(&g, |d| d == map::Decor::Banner) >= 3);
    }

    #[test]
    fn edric_takes_gifts_and_everyone_has_a_word_once_something_is_mended() {
        let edric = townsfolk::ALL.iter().position(|p| p.keeps_fund).expect("someone keeps the fund");
        assert_eq!(townsfolk::ALL.iter().filter(|p| p.keeps_fund).count(), 1);
        assert_eq!(townsfolk::ALL[edric].name, "Brother Edric");

        let mut g = Game::new(5);
        for who in 0..townsfolk::ALL.len() {
            g.open_talk(who, false);
            let choices = g.talk.as_ref().unwrap().choices();
            assert_eq!(choices.iter().any(|c| c.goto == Goto::Fund), who == edric, "who {who}");
            assert!(choices.iter().all(|c| c.goto != Goto::Remark), "nothing to remark on yet");
            g.end_talk();
        }

        // Pick the fund, give, and find the window works while talking.
        g.open_talk(edric, false);
        let at = g.talk.as_ref().unwrap().choices().iter().position(|c| c.goto == Goto::Fund).unwrap();
        g.talk_choose(at);
        assert!(g.talk.as_ref().unwrap().funding);
        g.gold = 100;
        g.donate(Restoration::Lanterns).unwrap();
        g.end_talk();

        // Once anything is finished, everyone can be asked how the town looks, and the farewell stays last.
        g.fund.give(Restoration::Winch, Restoration::Winch.cost());
        for who in 0..townsfolk::ALL.len() {
            g.open_talk(who, false);
            let choices = g.talk.as_ref().unwrap().choices();
            let at = choices.iter().position(|c| c.goto == Goto::Remark).expect("something to remark on");
            assert_eq!(choices.last().map(|c| c.goto), Some(Goto::End), "who {who}");
            g.talk_choose(at);
            let talk = g.talk.as_ref().unwrap();
            assert_eq!(talk.remark, Some(Restoration::Winch), "only what is done is remarked on");
            assert_eq!(talk.text(0), townsfolk::ALL[who].remarks[Restoration::Winch as usize]);
            assert_eq!(talk.choices().len(), 1, "one thing mended, one thing to say; then the farewell");
            g.end_talk();
        }
    }

    #[test]
    fn asking_again_gives_a_different_remark() {
        let mut g = Game::new(5);
        g.set_fund(Fund::from_names("winch,stair,banners"));
        g.open_talk(0, false);
        let ask = |g: &mut Game| {
            let at = g.talk.as_ref().unwrap().choices().iter().position(|c| c.goto == Goto::Remark).unwrap();
            g.talk_choose(at);
            g.talk.as_ref().unwrap().remark.unwrap()
        };
        let mut last = ask(&mut g);
        let mut heard = vec![last];
        for _ in 0..30 {
            let next = ask(&mut g);
            assert_ne!(next, last, "the same remark twice running");
            assert!(g.restored(next), "remarked on something not done");
            if !heard.contains(&next) {
                heard.push(next);
            }
            last = next;
        }
        assert_eq!(heard.len(), 3, "never heard all three: {heard:?}");
    }

    /// A level with only the player, standing at the middle of a straight corridor
    /// of floor running east to west (three tiles each way, walled beyond), so
    /// what a shove does is known. Returns the game and the corridor's middle.
    fn corridor() -> (Game, IVec2) {
        let mut g = Game::new(11);
        g.descend();
        g.actors.truncate(1);
        g.items.clear();
        let c = g.actors[0].pos;
        for y in -3..=3 {
            for x in -5..=5 {
                let floor = y == 0 && (-3..=3).contains(&x);
                g.map.set(c + ivec2(x, y), if floor { Tile::Floor } else { Tile::Wall });
            }
        }
        g.refresh_view();
        (g, c)
    }

    /// Adds a roused monster of `kind` at `at`, and returns its index.
    fn add(g: &mut Game, kind: Kind, at: IVec2) -> usize {
        let mut a = Actor::new(kind, at, 1);
        a.alert = true;
        a.cooldown = 0.3;
        g.actors.push(a);
        g.actors.len() - 1
    }

    fn raise_flare(g: &mut Game) {
        g.update(DT, &Input { flare: true, ..Default::default() });
    }

    #[test]
    fn the_flare_drives_back_and_staggers_everything_adjacent() {
        let (mut g, c) = corridor();
        let (east, west) = (add(&mut g, Kind::Goblin, c + ivec2(1, 0)), add(&mut g, Kind::Rat, c + ivec2(-1, 0)));
        g.actors[east].windup = 0.25;
        g.actors[east].windup_dir = ivec2(-1, 0);
        g.actors[west].windup = 0.1;
        raise_flare(&mut g);
        assert_eq!(g.actors[east].pos, c + ivec2(2, 0), "driven back a tile");
        assert_eq!(g.actors[west].pos, c + ivec2(-2, 0));
        for i in [east, west] {
            let a = &g.actors[i];
            assert_eq!(a.windup, 0.0, "the wind-up is broken");
            assert!(a.cooldown >= FLARE_STAGGER - 2.0 * DT, "and it is staggered: {}", a.cooldown);
        }
        assert_eq!(g.actors[0].hp, g.actors[0].max_hp, "nothing struck the lamplighter");
        assert!(g.sounds.iter().any(|&(s, _)| s == Sfx::Flare));
        assert!(g.flare_glow > 0.0, "the burst of light shows");
        assert!(g.actors[0].cooldown > 0.0, "raising the lamp costs a beat");
    }

    #[test]
    fn wick_ash_heals_a_little_for_each_foe_the_flare_drives_back() {
        let (mut g, c) = corridor();
        add(&mut g, Kind::Goblin, c + ivec2(1, 0));
        add(&mut g, Kind::Rat, c + ivec2(-1, 0));
        g.actors[0].hp = g.actors[0].max_hp - 10;
        g.curios.push(CurioId::WickAsh);
        raise_flare(&mut g);
        assert_eq!(g.actors[0].hp, g.actors[0].max_hp - 10 + 2 * ASH_HEAL);

        // Without it, or with nothing in reach, the flare heals nobody.
        let (mut plain, c) = corridor();
        add(&mut plain, Kind::Goblin, c + ivec2(1, 0));
        plain.actors[0].hp = plain.actors[0].max_hp - 10;
        raise_flare(&mut plain);
        assert_eq!(plain.actors[0].hp, plain.actors[0].max_hp - 10);
        let (mut alone, _) = corridor();
        alone.actors[0].hp = alone.actors[0].max_hp - 10;
        alone.curios.push(CurioId::WickAsh);
        raise_flare(&mut alone);
        assert_eq!(alone.actors[0].hp, alone.actors[0].max_hp - 10);
    }

    #[test]
    fn the_flare_leaves_what_is_out_of_reach_alone() {
        let (mut g, c) = corridor();
        let far = add(&mut g, Kind::Goblin, c + ivec2(3, 0));
        raise_flare(&mut g);
        assert_eq!(g.actors[far].pos, c + ivec2(3, 0));
        assert!(g.actors[far].cooldown < 0.5, "not staggered");
        assert!(g.flare_ready > 0.0, "though the flare is spent");
    }

    #[test]
    fn the_flare_takes_a_long_while_to_recover() {
        let (mut g, c) = corridor();
        let rat = add(&mut g, Kind::Rat, c + ivec2(1, 0));
        g.actors[rat].hp = 1000;
        raise_flare(&mut g);
        assert!(g.flare_ready > FLARE_COOLDOWN - 0.1);
        assert!((FLARE_COOLDOWN - 15.0).abs() <= 3.0, "12 to 15 seconds");
        // Pressing again too soon does nothing but complain.
        g.actors[rat].pos = c + ivec2(1, 0);
        g.sounds.clear();
        raise_flare(&mut g);
        assert_eq!(g.actors[rat].pos, c + ivec2(1, 0), "the rat is not shoved again");
        assert!(!g.sounds.iter().any(|&(s, _)| s == Sfx::Flare));
        // The ring drains as the lamp recovers, then it can be raised once more.
        let mut last = g.flare_cooldown();
        assert!(last > 0.9);
        for _ in 0..(FLARE_COOLDOWN / DT) as usize + 2 {
            g.actors[rat].cooldown = 100.0;
            g.update(DT, &Input::default());
            assert!(g.flare_cooldown() <= last);
            last = g.flare_cooldown();
        }
        assert_eq!(g.flare_cooldown(), 0.0);
        g.actors[rat].pos = c + ivec2(1, 0);
        raise_flare(&mut g);
        assert_eq!(g.actors[rat].pos, c + ivec2(2, 0));
    }

    #[test]
    fn the_flare_does_nothing_in_town() {
        let mut g = Game::new(3);
        raise_flare(&mut g);
        assert_eq!(g.flare_ready, 0.0, "no cooldown spent where there is nothing to drive off");
        assert!(!g.sounds.iter().any(|&(s, _)| s == Sfx::Flare));
    }

    #[test]
    fn the_flare_cannot_be_raised_while_drinking() {
        let (mut g, c) = corridor();
        let rat = add(&mut g, Kind::Rat, c + ivec2(1, 0));
        g.actors[0].hp = 1;
        g.potions = 1;
        g.update(DT, &Input { quaff: true, ..Default::default() });
        assert!(g.drinking > 0.0);
        g.actors[rat].pos = c + ivec2(1, 0);
        raise_flare(&mut g);
        assert_eq!(g.flare_ready, 0.0, "helpless while drinking");
    }

    #[test]
    fn a_monster_shoved_into_a_wall_takes_damage_and_reels_longer() {
        let (mut g, c) = corridor();
        let (plain, slammed) =
            (add(&mut g, Kind::Goblin, c + ivec2(-1, 0)), add(&mut g, Kind::Goblin, c + ivec2(3, 0)));
        g.actors[0].pos = c + ivec2(2, 0);
        let (hp, open_hp) = (g.actors[slammed].hp, g.actors[plain].hp);
        raise_flare(&mut g);
        assert_eq!(g.actors[slammed].pos, c + ivec2(3, 0), "nowhere to go");
        assert_eq!(g.actors[slammed].hp, hp - SLAM_DAMAGE, "slammed into the wall");
        assert!(g.actors[slammed].cooldown >= FLARE_STAGGER + SLAM_STAGGER - 2.0 * DT, "and reels longer");
        assert_eq!(g.actors[plain].hp, open_hp, "one with room to fly is unhurt");
    }

    #[test]
    fn a_slam_can_kill() {
        let (mut g, c) = corridor();
        let rat = add(&mut g, Kind::Rat, c + ivec2(3, 0));
        g.actors[rat].hp = SLAM_DAMAGE;
        g.knock_back(rat, ivec2(1, 0), KNOCKBACK_STAGGER);
        assert!(!g.actors[rat].alive);
        assert_eq!(g.kills, 1);
    }

    #[test]
    fn every_shove_has_consequences_not_just_the_flare() {
        // A crit (or a punished whiff) that drives a monster into the wall slams it too.
        let (mut g, c) = corridor();
        let rat = add(&mut g, Kind::Rat, c + ivec2(3, 0));
        g.actors[0].pos = c + ivec2(2, 0);
        g.actors[rat].hp = 1000;
        g.actors[rat].exposed = 10.0;
        let hp = g.actors[rat].hp;
        g.attack(0, rat);
        let dealt = hp - g.actors[rat].hp;
        assert!(dealt > SLAM_DAMAGE, "the blow and the slam both land: {dealt}");
        assert!(g.actors[rat].cooldown >= KNOCKBACK_STAGGER + SLAM_STAGGER - DT);
    }

    #[test]
    fn a_monster_shoved_into_another_staggers_them_both() {
        let (mut g, c) = corridor();
        let (front, back) = (add(&mut g, Kind::Goblin, c + ivec2(1, 0)), add(&mut g, Kind::Skeleton, c + ivec2(2, 0)));
        g.actors[back].windup = 0.3;
        let hps = (g.actors[front].hp, g.actors[back].hp);
        raise_flare(&mut g);
        assert_eq!(g.actors[front].pos, c + ivec2(1, 0), "it can't move through the other");
        assert_eq!(g.actors[back].pos, c + ivec2(2, 0));
        assert_eq!(g.actors[back].windup, 0.0, "the one behind loses its wind-up");
        for i in [front, back] {
            assert!(g.actors[i].cooldown >= FLARE_STAGGER + SLAM_STAGGER - 2.0 * DT, "{i} reels");
        }
        assert_eq!((g.actors[front].hp, g.actors[back].hp), hps, "neither is hurt");
    }

    #[test]
    fn a_monster_shoved_into_water_is_slowed_for_two_seconds() {
        let (mut g, c) = corridor();
        g.map.set(c + ivec2(2, 0), Tile::Water);
        let rat = add(&mut g, Kind::Rat, c + ivec2(1, 0));
        g.actors[rat].hp = 1000;
        raise_flare(&mut g);
        assert_eq!(g.actors[rat].pos, c + ivec2(2, 0));
        assert!((g.actors[rat].slowed - WATER_SLOW_TIME).abs() < 3.0 * DT);
        // Its next step, onto dry floor, drags as if it were wading.
        assert!(g.try_act(rat, ivec2(1, 0)));
        let walk = Kind::Rat.stats().move_delay;
        assert!((g.actors[rat].cooldown - walk * WATER_SLOWDOWN).abs() < 1e-4, "{}", g.actors[rat].cooldown);
        // Two seconds on, it has shaken it off.
        g.actors[rat].cooldown = 100.0;
        for _ in 0..(WATER_SLOW_TIME / DT) as usize + 5 {
            g.update(DT, &Input::default());
        }
        assert_eq!(g.actors[rat].slowed, 0.0);
        g.actors[rat].pos = c + ivec2(-1, 0);
        assert!(g.try_act(rat, ivec2(-1, 0)));
        assert!((g.actors[rat].cooldown - walk).abs() < 1e-4);
    }

    #[test]
    fn the_warden_gives_no_ground_to_the_flare_and_its_cleave_still_falls() {
        let (mut g, c) = corridor();
        let w = add(&mut g, Kind::Warden, c + ivec2(1, 0));
        g.actors[w].windup = 0.3;
        g.actors[w].cleave = 0.3;
        g.actors[w].cleave_arc = vec![c];
        g.actors[w].cooldown = 5.0;
        let hp = g.actors[w].hp;
        raise_flare(&mut g);
        let warden = &g.actors[w];
        assert_eq!(warden.pos, c + ivec2(1, 0), "the Warden is not moved");
        assert_eq!(warden.hp, hp, "nor slammed");
        assert_eq!(warden.windup, 0.0, "its ordinary blow is broken");
        assert!(warden.cleave > 0.0, "but the cleave is not");
        // The cleave comes down on the lamplighter all the same.
        let before = g.actors[0].hp;
        for _ in 0..(0.3 / DT) as usize + 2 {
            g.update(DT, &Input::default());
        }
        assert!(g.actors[0].hp < before, "the cleave lands");
    }

    #[test]
    fn the_flare_dazzles_the_wardens_chain_cast_away() {
        let (mut g, c) = corridor();
        let w = add(&mut g, Kind::Warden, c + ivec2(3, 0));
        let spec = warden_chain();
        let path = g.chain_path(c + ivec2(3, 0), c, spec.reach);
        assert!(path.contains(&c));
        g.actors[w].chain = spec.windup;
        g.actors[w].chain_path = path;
        g.actors[w].cooldown = 0.0;
        let hp = g.actors[0].hp;
        raise_flare(&mut g);
        assert_eq!(g.actors[w].chain, 0.0, "the cast is cancelled");
        assert!(g.actors[w].chain_path.is_empty());
        assert_eq!(g.actors[w].pos, c + ivec2(3, 0));
        assert!(g.actors[w].cooldown >= FLARE_STAGGER - 2.0 * DT, "and the Warden is thrown off its stride");
        for _ in 0..(spec.windup / DT) as usize + 2 {
            g.update(DT, &Input::default());
        }
        assert_eq!(g.actors[0].hp, hp, "no chain came");
        assert_eq!(g.actors[0].pos, c, "and you were not dragged");
    }

    #[test]
    fn a_save_from_before_the_flare_still_loads_with_it_ready() {
        fn strip(v: &mut serde_json::Value) {
            match v {
                serde_json::Value::Object(m) => {
                    m.remove("flare_ready");
                    m.remove("slowed");
                    m.values_mut().for_each(strip);
                }
                serde_json::Value::Array(a) => a.iter_mut().for_each(strip),
                _ => {}
            }
        }
        let (mut g, c) = corridor();
        add(&mut g, Kind::Rat, c + ivec2(1, 0));
        g.flare_ready = 5.0;
        let mut json: serde_json::Value = serde_json::from_str(&crate::save::to_json(&g)).unwrap();
        assert!(json.to_string().contains("flare_ready"), "the cooldown is saved");
        strip(&mut json);
        let g = crate::save::from_json(&json.to_string()).expect("an older save loads");
        assert_eq!(g.flare_ready, 0.0);
        assert_eq!(g.actors[1].slowed, 0.0);
    }

    // ------------------------------------------------ what restoring Hollowmere unlocks

    /// Every curio `g` can roll before the pool runs dry.
    fn whole_curio_pool(g: &mut Game) -> Vec<CurioId> {
        let mut rng = Rng::new(3);
        // Enough rolls for the cursed ones to come up too.
        (0..200).filter_map(|_| g.roll_curio(&mut rng)).collect()
    }

    #[test]
    fn the_towns_curios_turn_up_only_once_their_restoration_is_done() {
        let towns: Vec<_> = curio::ALL.iter().filter(|c| c.unlocked_by.is_some()).collect();
        assert!(!towns.is_empty());
        let base = curio::ALL.len() - towns.len();
        assert_eq!(whole_curio_pool(&mut Game::new(1)).len(), base, "a ruined town adds nothing");

        for c in &towns {
            let r = c.unlocked_by.unwrap();
            let mut g = Game::new(1);
            g.set_fund(Fund::from_names(r.info().id));
            let pool = whole_curio_pool(&mut g);
            assert!(pool.contains(&c.id), "{} not unlocked by its restoration", c.name);
            assert_eq!(pool.len(), base + towns.iter().filter(|o| o.unlocked_by == Some(r)).count());
        }
        let mut all = Game::new(1);
        all.set_fund(Fund::complete());
        assert_eq!(whole_curio_pool(&mut all).len(), curio::ALL.len());
    }

    #[test]
    fn a_daily_descent_holds_the_same_curios_whatever_the_town_has_been_given() {
        let mut g = Game::new(1);
        g.set_fund(Fund::complete());
        g.daily = Some(20261007);
        let mut rng = Rng::new(3);
        let rolled: Vec<CurioId> = (0..40).filter_map(|_| g.roll_curio(&mut rng)).collect();
        assert!(rolled.iter().all(|&id| curio::ALL.iter().any(|c| c.id == id && c.unlocked_by.is_none())));
    }

    #[test]
    fn every_restoration_that_opens_curios_has_one_and_the_others_open_bounties() {
        for info in restore::ALL {
            let has_curio = curio::ALL.iter().any(|c| c.unlocked_by == Some(info.which));
            assert_eq!(has_curio, info.unlocks == restore::Pool::Curio, "{} says it opens the wrong thing", info.id);
        }
    }

    #[test]
    fn the_well_bucket_drinks_twice_as_fast_and_heals_a_quarter_less() {
        let drink = |bucket: bool| {
            let mut g = duel(Kind::Slime, 2);
            g.actors.truncate(1);
            g.potions = 1;
            g.actors[0].hp = 1;
            if bucket {
                g.curios = vec![CurioId::WellBucket];
            }
            g.quaff();
            let mut t = 0.0;
            while g.drink_progress().is_some() {
                g.update(DT, &Input::default());
                t += DT;
            }
            (t, g.actors[0].hp - 1)
        };
        let ((plain_t, plain_heal), (bucket_t, bucket_heal)) = (drink(false), drink(true));
        assert!((bucket_t - plain_t / 2.0).abs() < 0.1, "{bucket_t} vs {plain_t}");
        assert_eq!(bucket_heal, plain_heal * 3 / 4);
    }

    #[test]
    fn the_nave_ribbon_keeps_doors_you_open_from_giving_you_away() {
        for ribbon in [false, true] {
            let (mut g, door, before, _) = door_level();
            put_player(&mut g, before);
            if ribbon {
                g.curios = vec![CurioId::NaveRibbon];
            }
            assert!(g.try_act(0, door - before));
            let marked = g.map.doors.iter().any(|w| w.pos == door && w.tampered);
            assert_eq!(marked, !ribbon, "ribbon: {ribbon}");
        }
    }

    /// A game with nothing else for Hask to post, so only a restoration's trip is left.
    fn hask_with_only_what_was_restored(names: &str) -> Game {
        let mut g = Game::new(5);
        g.potions = 0;
        g.set_fund(Fund::from_names(names));
        g
    }

    #[test]
    fn hask_has_nothing_to_post_until_the_lanterns_or_stair_are_mended() {
        for names in ["", "winch,banners"] {
            let mut g = hask_with_only_what_was_restored(names);
            let said = ask_hask(&mut g);
            assert!(said.contains("Nothing to post"), "{names}: {said}");
            assert!(g.bounty.is_none());
        }
        let mut g = hask_with_only_what_was_restored("lanterns");
        let said = ask_hask(&mut g);
        assert!(said.contains("lanterns"), "{said}");
        assert_eq!(g.bounty.unwrap().task, Task::Scout { depth: 2 });
        let mut g = hask_with_only_what_was_restored("stair");
        let said = ask_hask(&mut g);
        assert!(said.contains("stair"), "{said}");
        assert_eq!(g.bounty.unwrap().task, Task::Unscathed { depth: 2 });
    }

    #[test]
    fn a_scouting_trip_pays_on_return_and_drinking_does_not_spoil_it() {
        let mut g = hask_with_only_what_was_restored("lanterns");
        ask_hask(&mut g);
        g.talk_choose(0);
        g.end_talk();
        let gold = g.gold;
        g.descend();
        g.descend();
        g.potions = 1;
        g.actors[0].hp = 1;
        g.quaff();
        g.update(DT, &Input::default());
        assert!(g.bounty.unwrap().reached, "a drink forfeited a plain scouting trip");
        g.ascend();
        g.ascend();
        assert_eq!(g.bounty.unwrap().stage, Stage::Done);
        ask_hask(&mut g);
        g.talk_choose(0);
        assert_eq!(g.gold, gold + Task::Scout { depth: 2 }.reward());
    }

    #[test]
    fn a_blow_taken_below_forfeits_the_unhurt_trip_but_one_taken_before_does_not() {
        let mut g = hask_with_only_what_was_restored("stair");
        g.hits_taken = 4;
        ask_hask(&mut g);
        g.talk_choose(0);
        g.end_talk();
        assert_eq!(g.bounty.unwrap().hits, 4);
        g.descend();
        g.update(DT, &Input::default());
        assert!(g.bounty.is_some_and(|b| b.stage == Stage::Taken), "a blow from before was held against it");
        g.hits_taken += 1;
        g.update(DT, &Input::default());
        assert!(g.bounty.is_none(), "a blow taken below should forfeit it");
    }

    #[test]
    fn an_unhurt_trip_made_whole_is_done_on_return() {
        let mut g = hask_with_only_what_was_restored("stair");
        ask_hask(&mut g);
        g.talk_choose(0);
        g.end_talk();
        g.descend();
        g.descend();
        g.update(DT, &Input::default());
        g.ascend();
        g.ascend();
        assert_eq!(g.bounty.unwrap().stage, Stage::Done);
    }

    #[test]
    fn what_hask_posts_is_unchanged_by_a_town_left_in_ruin() {
        // The extras must not disturb the roll for a player who has given nothing.
        let mut a = Game::new(5);
        let mut b = Game::new(5);
        b.set_fund(Fund::from_names("winch,banners"));
        ask_hask(&mut a);
        ask_hask(&mut b);
        assert_eq!(a.bounty, b.bounty);
        assert_eq!(a.folk_rng.next_u64(), b.folk_rng.next_u64());
    }

    /// A bounty already done, waiting to be paid.
    fn owed(task: Task) -> Bounty {
        Bounty { stage: Stage::Done, ..Bounty::offer(task) }
    }

    #[test]
    fn a_hard_bounty_pays_a_curio_besides_the_gold() {
        let mut g = Game::new(5);
        let task = Task::ClearCloset { depth: 3, closet: 0 };
        g.bounty = Some(owed(task));
        let gold = g.gold;
        let said = ask_hask(&mut g);
        assert!(said.contains("trinket"), "{said}");
        g.talk_choose(0); // "Thank you, Captain."
        assert_eq!(g.gold, gold + task.reward());
        assert_eq!(g.curios.len(), 1, "one curio");
        assert_eq!(g.curios_found, g.curios, "counted as found, so it turns up nowhere else");
    }

    #[test]
    fn an_easy_bounty_pays_gold_only() {
        let mut g = Game::new(5);
        g.bounty = Some(owed(Task::ClearCloset { depth: 1, closet: 0 }));
        let said = ask_hask(&mut g);
        assert!(!said.contains("trinket"), "{said}");
        g.talk_choose(0);
        assert!(g.curios.is_empty());
        assert!(!Bounty::offer(Task::NoDrink { depth: 3 }).curio && Bounty::offer(Task::NoDrink { depth: 4 }).curio);
    }

    #[test]
    fn a_full_pouch_gets_the_curio_at_its_feet_to_choose_over() {
        let mut g = Game::new(5);
        g.curios = vec![CurioId::RatBoneCharm, CurioId::WardensKeys, CurioId::CloversCollar];
        g.curios_found = g.curios.clone();
        g.bounty = Some(owed(Task::NoDrink { depth: 5 }));
        ask_hask(&mut g);
        g.talk_choose(0);
        assert_eq!(g.curios.len(), curio::MAX_CARRIED);
        let here = g.actors[0].pos;
        let ItemKind::Curio(lying) = g.items.iter().find(|it| it.pos == here).expect("set down").kind else {
            panic!("not a curio")
        };
        g.end_talk();
        g.update(DT, &Input::default());
        assert_eq!(g.offer, Some(lying), "offered as a swap");
    }

    #[test]
    fn a_bounty_saved_before_curios_still_loads() {
        let b: Bounty =
            serde_json::from_str(r#"{"task":{"NoDrink":{"depth":5}},"reward":105,"stage":"Done","reached":true}"#)
                .expect("loads");
        assert!(!b.curio);
    }

    /// Every level has two to four braziers, so depth 3 always has something to light. (On depth 1
    /// lighting them is the floor's own duty, which Hask doesn't post.)
    #[test]
    fn hask_posts_braziers_left_cold_and_pays_when_they_are_all_lit() {
        let mut g = Game::new(8);
        g.enter_level(3, Arrival::Ladder);
        let spots = g.map.braziers.clone();
        let all = spots.len();
        g.enter_level(0, Arrival::StairsDown);
        g.potions = 0;
        // Put the closets out of the way so braziers are all there is to post.
        g.levels.get_mut(&3).unwrap().monsters.retain(|a| a.closet.is_none());
        let said = ask_hask(&mut g);
        assert!(said.contains("braziers") && said.contains("depth 3"), "{said}");
        assert_eq!(g.bounty.unwrap().task, Task::LightBraziers { depth: 3 });
        g.talk_choose(0); // "I'll take it."
        let gold = g.gold;
        g.enter_level(3, Arrival::Ladder);
        // Lit one by one; the last is what counts.
        for &b in &spots[..all - 1] {
            g.map.set_decor(b, map::Decor::BrazierLit);
        }
        g.update(DT, &Input::default());
        assert_eq!(g.bounty.unwrap().stage, Stage::Taken);
        g.map.set_decor(spots[all - 1], map::Decor::BrazierLit);
        g.update(DT, &Input::default());
        assert_eq!(g.bounty.unwrap().stage, Stage::Done);
        g.enter_level(0, Arrival::StairsDown);
        ask_hask(&mut g);
        g.talk_choose(0);
        assert_eq!(g.gold, gold + Task::LightBraziers { depth: 3 }.reward());
    }

    // -------------------------------------------------------------- chests and lamp oils

    /// A corridor with a shut chest just east of the lamplighter.
    fn beside_a_chest(seed: u64) -> (Game, IVec2) {
        let (mut g, c) = corridor();
        g.town_seed = seed;
        let chest = c + ivec2(1, 0);
        g.map.set_decor(chest, Decor::Chest);
        (g, chest)
    }

    fn step(g: &mut Game, dir: IVec2) {
        g.actors[0].cooldown = 0.0;
        g.update(DT, &Input { dir, ..Default::default() });
    }

    #[test]
    fn a_chest_opens_once_to_a_shove_or_to_use_and_always_pays() {
        for by_use in [false, true] {
            let (mut g, chest) = beside_a_chest(1);
            let (me, gold) = (g.actors[0].pos, g.gold);
            let input =
                Input { dir: if by_use { IVec2::ZERO } else { ivec2(1, 0) }, descend: by_use, ..Default::default() };
            g.update(DT, &input);
            assert_eq!(g.map.decor(chest), Decor::ChestOpen);
            assert_eq!(g.actors[0].pos, me, "it stands in the way");
            assert!(g.gold > gold);
            assert!(g.sounds.iter().any(|&(s, _)| s == Sfx::ChestOpen));
            // It is empty now, and stays so in a save.
            let gold = g.gold;
            g.actors[0].cooldown = 0.0;
            g.update(DT, &input);
            assert_eq!((g.gold, g.map.chest_near(me)), (gold, None));
            let json = serde_json::to_string(&g).unwrap();
            let loaded: Game = serde_json::from_str(&json).unwrap();
            assert_eq!(loaded.map.decor(chest), Decor::ChestOpen);
            assert_eq!(loaded.oil, g.oil);
        }
    }

    #[test]
    fn chests_hold_gold_curios_and_now_and_then_an_oil() {
        let (mut plain, mut curios, mut oils) = (0, 0, 0);
        for seed in 0..400 {
            let (mut g, _) = beside_a_chest(seed);
            step(&mut g, ivec2(1, 0));
            let (mut again, _) = beside_a_chest(seed);
            step(&mut again, ivec2(1, 0));
            assert_eq!((g.gold, &g.curios, g.oil), (again.gold, &again.curios, again.oil), "the seed settles it");
            match (g.curios.len(), g.oil) {
                (0, None) => plain += 1,
                (1, None) => curios += 1,
                (0, Some(_)) => oils += 1,
                other => panic!("too generous: {other:?}"),
            }
        }
        assert!(plain > curios && curios > 60 && (60..140).contains(&oils), "{plain} {curios} {oils}");
    }

    #[test]
    fn a_curio_from_a_chest_waits_underfoot_for_a_full_pouch() {
        let full = vec![CurioId::WickAsh, CurioId::RatBoneCharm, CurioId::CloversCollar];
        let g = (0..100)
            .map(|seed| {
                let (mut g, _) = beside_a_chest(seed);
                (g.curios, g.curios_found) = (full.clone(), full.clone());
                step(&mut g, ivec2(1, 0));
                g.update_offer();
                g
            })
            .find(|g| g.offer.is_some())
            .expect("no chest held a curio");
        assert_eq!(g.curios, full);
    }

    #[test]
    fn a_second_oil_is_set_down_and_swaps_both_ways() {
        let (mut g, me) = (0..100)
            .map(|seed| {
                let (mut g, _) = beside_a_chest(seed);
                g.oil = Some(OilId::Ember);
                step(&mut g, ivec2(1, 0));
                let me = g.actors[0].pos;
                (g, me)
            })
            .find(|(g, _)| !g.items.is_empty() && matches!(g.items[0].kind, ItemKind::Oil(_)))
            .expect("no chest held an oil");
        assert_eq!(g.oil, Some(OilId::Ember), "the choice is the lamplighter's");
        let (ItemKind::Oil(new), at) = (g.items[0].kind, g.items[0].pos) else { unreachable!() };
        assert!(new != OilId::Ember && at != me);
        step(&mut g, at - me);
        assert_eq!(g.oil, Some(new));
        assert_eq!((g.items.len(), g.items[0].kind, g.items[0].pos), (1, ItemKind::Oil(OilId::Ember), at));
        // Off and on again takes the old one back.
        step(&mut g, me - at);
        step(&mut g, at - me);
        assert_eq!(g.oil, Some(OilId::Ember));
    }

    #[test]
    fn ember_oil_burns_what_the_flare_drives_back_until_water_puts_it_out() {
        let run = |wet: bool| {
            let (mut g, c) = corridor();
            g.oil = Some(OilId::Ember);
            let goblin = add(&mut g, Kind::Goblin, c + ivec2(1, 0));
            let far = add(&mut g, Kind::Goblin, c + ivec2(3, 0));
            (g.actors[goblin].hp, g.actors[far].hp) = (500, 500);
            if wet {
                g.map.set(c + ivec2(2, 0), Tile::Water);
            }
            g.actors[0].hp = 10_000;
            raise_flare(&mut g);
            let after = g.actors[goblin].hp;
            for _ in 0..(4.0 / DT) as usize {
                g.update(DT, &Input::default());
            }
            assert_eq!(g.actors[far].hp, 500, "it doesn't spread");
            after - g.actors[goblin].hp
        };
        let burned = run(false);
        assert!((5..=6).contains(&burned), "a point each half second for three: {burned}");
        assert_eq!(run(true), 0);
    }

    #[test]
    fn frost_oil_freezes_two_tiles_out_without_a_shove_but_not_the_warden() {
        let (mut g, c) = corridor();
        g.oil = Some(OilId::Frost);
        let (near, off) = (add(&mut g, Kind::Goblin, c + ivec2(1, 0)), add(&mut g, Kind::Rat, c + ivec2(-2, 0)));
        g.actors[near].windup = 0.2;
        g.actors[near].windup_dir = ivec2(-1, 0);
        raise_flare(&mut g);
        let hp = g.actors[0].hp;
        for _ in 0..(2.0 / DT) as usize {
            g.update(DT, &Input::default());
        }
        assert_eq!((g.actors[near].pos, g.actors[off].pos), (c + ivec2(1, 0), c + ivec2(-2, 0)), "held in place");
        assert_eq!(g.actors[0].hp, hp, "and harmless");
        for _ in 0..(3.0 / DT) as usize {
            g.update(DT, &Input::default());
        }
        assert_ne!(g.actors[off].pos, c + ivec2(-2, 0), "until it thaws");

        let (mut g, c) = corridor();
        g.oil = Some(OilId::Frost);
        let warden = add(&mut g, Kind::Warden, c + ivec2(1, 0));
        raise_flare(&mut g);
        assert_eq!(g.actors[warden].oiled.frozen, 0.0);
    }

    #[test]
    fn storm_oil_leaps_from_foe_to_foe_but_not_through_walls() {
        let (mut g, c) = corridor();
        g.oil = Some(OilId::Storm);
        // Two in a chain, and one behind the corridor's wall.
        let a = add(&mut g, Kind::Goblin, c + ivec2(2, 0));
        let b = add(&mut g, Kind::Goblin, c + ivec2(3, 0));
        g.map.set(c + ivec2(0, -2), Tile::Floor);
        let walled = add(&mut g, Kind::Goblin, c + ivec2(0, -2));
        for i in [a, b, walled] {
            g.actors[i].hp = 100;
        }
        raise_flare(&mut g);
        assert_eq!([a, b, walled].map(|i| 100 - g.actors[i].hp), [5, 5, 0]);
    }

    #[test]
    fn grave_oils_mark_bursts_the_slain_among_the_rest_and_can_chain() {
        let (mut g, c) = corridor();
        g.oil = Some(OilId::Grave);
        let foes: Vec<usize> = (1..=3).map(|x| add(&mut g, Kind::Goblin, c + ivec2(x, 0))).collect();
        g.actors[foes[2]].hp = 100;
        raise_flare(&mut g);
        assert!(foes.iter().all(|&i| g.actors[i].oiled.marked > 0.0));
        // The first falls; its burst finishes the second, whose own burst reaches the third.
        (g.actors[foes[0]].pos, g.actors[foes[1]].pos) = (c + ivec2(1, 0), c + ivec2(2, 0));
        (g.actors[foes[1]].hp, g.actors[foes[2]].hp) = (3, 100);
        let (hp, kills) = (g.actors[0].hp, g.kills);
        g.kill(foes[0]);
        assert_eq!(g.kills, kills + 2);
        assert_eq!(g.actors[foes[2]].hp, 100 - 7);
        assert_eq!(g.actors[0].hp, hp, "never the lamplighter");

        // Once the mark has faded a death is only a death.
        let (mut g, c) = corridor();
        let (a, b) = (add(&mut g, Kind::Goblin, c + ivec2(1, 0)), add(&mut g, Kind::Goblin, c + ivec2(2, 0)));
        let hp = g.actors[b].hp;
        g.kill(a);
        assert_eq!(g.actors[b].hp, hp);
    }
}
