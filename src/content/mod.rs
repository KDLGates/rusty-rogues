//! The game's content, as data. Everything that gives the Underkeep its identity
//! (the creatures in it, the themes its levels are built from, the props that
//! furnish them, the town above and the quest that runs through all of it) is a
//! definition in one of these modules. The simulation, the generators and the
//! renderer read definitions through handles (`Kind`, `Theme`, `Decor`,
//! `Milestone`) and never compare against a particular creature or theme, so the
//! content can change, or be picked from a larger set, without touching them.
//!
//! | Module | Defines |
//! | --- | --- |
//! | `monsters` | `MonsterDef`: stats, spawning, movement, abilities, looks, for every creature |
//! | `themes` | `ThemeDef`: layout, furnishing, palette, ambience, signs; `BANDS` says which depths use which |
//! | `shapes` | `ShapeDef`: how a floor's rooms or caves are arranged; `ThemeDef::shapes` says which suit a theme |
//! | `props` | `PropDef`: how each furnishing is drawn; `Dressing`: recipes for furnishing a room |
//! | `haunts` | `HauntDef`: how an area is furnished as some creature's home, so its look hints at who lives there |
//! | `duties` | `DutyDef`: the one thing to be done on a floor besides leaving it, and what it pays |
//! | `scores` | `ScoreDef`: which music each kind of place has (written in `tools/compose/`); a theme names its own |
//! | `quest` | `Quest`: the boss and its hall, the relic it drops, the ending, and the `Milestone`s |
//! | `hearsay` | `DECK`: what each villager says of the lamplighter's last trip, by `deeds::Fact` |
//! | `town` | `Town`: Hollowmere's buildings, lanes, well, pond, and where townsfolk keep to |
//!
//! Characters who talk, and what they say and sell, are in `townsfolk`, and the
//! words players read are in `lore`; definitions point at both.
//!
//! Each definition has a stable `id`, and each handle can be written as that id
//! and read back (`Kind::id` and `Kind::from_id`, and so on), which is what a
//! saved game should store.
//!
//! To add content: append a definition to its table (and a handle constant if
//! code or tests should name it), give it a sprite or sound if it needs a new
//! one, and run the tests: `tests` below checks that the tables agree with each
//! other and with the rest of the game.

// The catalogue is wider than the game reads today: ids and lookups are there for
// saves and generators, and handles for the creatures that only tests name.
#![allow(dead_code)]

pub mod duties;
pub mod haunts;
pub mod hearsay;
pub mod monsters;
pub mod nights;
pub mod props;
pub mod quest;
pub mod scores;
pub mod shapes;
pub mod themes;
pub mod town;

#[cfg(test)]
mod tests {
    use super::duties::{DUTIES, Duty, Task};
    use super::haunts::{HAUNTS, Haunt};
    use super::monsters::{Kind, MONSTERS};
    use super::props::{DRESSINGS, Decor, Form, PROPS};
    use super::quest::{Milestone, QUEST};
    use super::themes::{BANDS, Furnish, Layout, Style, THEMES, Theme};
    use super::town::{Furnishing, TOWN};
    use crate::map::LAST_CRYPT;
    use crate::restore;
    use crate::tileset::COUNT;
    use crate::townsfolk;
    use crate::voxel::Prop;
    use macroquad::prelude::IVec2;

    fn all_distinct(what: &str, ids: impl IntoIterator<Item = &'static str>) {
        let mut seen = Vec::new();
        for id in ids {
            assert!(!seen.contains(&id), "two {what} are called `{id}`");
            seen.push(id);
        }
    }

    #[test]
    fn saves_write_handles_as_ids() {
        assert_eq!(serde_json::to_string(&Kind::Eel).unwrap(), "\"eel\"");
        assert_eq!(serde_json::to_string(&Theme::DrownedCaves).unwrap(), "\"drowned_caves\"");
        assert_eq!(serde_json::to_string(&Decor::Candles).unwrap(), "\"candles\"");
        assert_eq!(serde_json::to_string(&Milestone::BellRung).unwrap(), "\"bell_rung\"");
        assert_eq!(serde_json::from_str::<Kind>("\"warden\"").unwrap(), Kind::Warden);
        assert!(serde_json::from_str::<Kind>("\"dragon\"").is_err(), "an unknown id is an error, not a guess");
    }

    #[test]
    fn handles_name_their_definitions() {
        let kinds = [
            (Kind::Player, "player"),
            (Kind::Rat, "rat"),
            (Kind::Slime, "slime"),
            (Kind::Goblin, "goblin"),
            (Kind::Skeleton, "skeleton"),
            (Kind::Gloamwing, "gloamwing"),
            (Kind::Cragback, "cragback"),
            (Kind::Eel, "eel"),
            (Kind::Warden, "warden"),
            (Kind::Slagspitter, "slagspitter"),
            (Kind::HollowMother, "hollow-mother"),
            (Kind::EggSac, "egg-sac"),
            (Kind::Mite, "mite"),
            (Kind::Restless, "restless"),
        ];
        assert_eq!(kinds.len(), MONSTERS.len());
        for (kind, id) in kinds {
            assert_eq!(kind.id(), id);
            assert_eq!(Kind::from_id(id), Some(kind));
        }
        let themes = [
            (Theme::Town, "town"),
            (Theme::Undercroft, "undercroft"),
            (Theme::Crypt, "crypt"),
            (Theme::Ossuary, "ossuary"),
            (Theme::Caverns, "caverns"),
            (Theme::DrownedCaves, "drowned_caves"),
            (Theme::BlackHollows, "black_hollows"),
        ];
        assert_eq!(themes.len(), THEMES.len());
        for (theme, id) in themes {
            assert_eq!(theme.id(), id);
            assert_eq!(Theme::from_id(id), Some(theme));
        }
        let decor = [
            (Decor::None, "none"),
            (Decor::Slab, "slab"),
            (Decor::Candles, "candles"),
            (Decor::CobwebLeft, "cobweb_left"),
            (Decor::CobwebRight, "cobweb_right"),
            (Decor::Rubble, "rubble"),
            (Decor::Rug, "rug"),
            (Decor::Mushrooms, "mushrooms"),
            (Decor::Banner, "banner"),
            (Decor::Shelf, "shelf"),
            (Decor::Table, "table"),
            (Decor::Stool, "stool"),
            (Decor::Bed, "bed"),
            (Decor::Barrel, "barrel"),
            (Decor::Crate, "crate"),
            (Decor::Hearth, "hearth"),
            (Decor::Counter, "counter"),
            (Decor::Rack, "rack"),
            (Decor::Pew, "pew"),
            (Decor::Altar, "altar"),
            (Decor::Headstone, "headstone"),
            (Decor::BonePile, "bone_pile"),
            (Decor::Bones, "bones"),
            (Decor::Chest, "chest"),
            (Decor::Coins, "coins"),
            (Decor::Goblets, "goblets"),
            (Decor::Sack, "sack"),
            (Decor::Nest, "nest"),
            (Decor::Urn, "urn"),
            (Decor::Ooze, "ooze"),
            (Decor::Stalagmite, "stalagmite"),
            (Decor::Boulder, "boulder"),
            (Decor::LanternCold, "lantern_cold"),
            (Decor::LanternLit, "lantern_lit"),
            (Decor::WinchBroken, "winch_broken"),
            (Decor::WinchMended, "winch_mended"),
            (Decor::Steps, "steps"),
            (Decor::Embers, "embers"),
            (Decor::BrazierCold, "brazier_cold"),
            (Decor::BrazierLit, "brazier_lit"),
            (Decor::ChestOpen, "chest_open"),
            (Decor::NameStone, "name_stone"),
            (Decor::Rested, "rested"),
            (Decor::RugDown, "rug_down"),
        ];
        assert_eq!(decor.len(), PROPS.len());
        for (d, id) in decor {
            assert_eq!(d.id(), id);
            assert_eq!(Decor::from_id(id), Some(d));
        }
        for m in QUEST.milestones() {
            assert_eq!(Milestone::from_id(m.id()), Some(m));
        }
    }

    #[test]
    fn names_are_unique() {
        all_distinct("creatures", MONSTERS.iter().map(|m| m.id));
        all_distinct("themes", THEMES.iter().map(|t| t.id));
        all_distinct("props", PROPS.iter().map(|p| p.id));
        all_distinct("duties", DUTIES.iter().map(|d| d.id));
        all_distinct("dressings", DRESSINGS.iter().map(|d| d.id));
        all_distinct("townsfolk", townsfolk::ALL.iter().map(|p| p.id));
        all_distinct("milestones", QUEST.milestones().map(|m| m.id()));
    }

    #[test]
    fn each_duty_has_a_floor_to_itself_that_suits_it() {
        for (i, d) in DUTIES.iter().enumerate() {
            // Depth 0 is a later duty, with no floor of its own.
            if d.depth > 0 {
                assert!(DUTIES[..i].iter().all(|e| e.depth != d.depth), "depth {} has two duties", d.depth);
                assert_eq!(Duty::of(d.depth), Duty::from_id(d.id));
            }
            assert!(d.gold > 0 && d.goal.len() <= 32 && d.done.len() <= 32, "{}", d.id);
            if let Task::Return { walker } = d.task {
                let def = walker.stats();
                assert!(def.traits.restless.is_some_and(|r| r.fallen < COUNT), "{} can be put down", def.id);
                assert!(def.spawn.is_none() && def.xp == 0, "{} would turn up, or pay, for more than its duty", def.id);
                assert!(!Theme::for_depth(d.depth).is_cave(), "a niche is cut in worked stone");
            }
        }
    }

    #[test]
    fn sprites_and_models_exist() {
        for m in &MONSTERS {
            assert!(m.sprite < COUNT, "{} has no sprite", m.id);
            assert!(m.hp > 0 && m.move_delay > 0.0 && m.scale > 0.0, "{} has odd numbers", m.id);
        }
        for p in &PROPS {
            match p.form {
                Form::Nothing => {}
                Form::Standing { model, .. } => assert!(Prop::ALL.contains(&model), "{} has no model", p.id),
                Form::Strewn { models } => {
                    assert!(!models.is_empty() && models.iter().all(|m| Prop::ALL.contains(m)), "{}", p.id)
                }
                Form::Flat { sprite, .. } | Form::Hanging { sprite } => assert!(sprite < COUNT, "{}", p.id),
            }
        }
        assert!(QUEST.relic.sprite < COUNT);
    }

    #[test]
    fn creatures_spawn_by_depth_and_bosses_never_do() {
        assert!(Kind::spawnable(0).next().is_none());
        let first: Vec<Kind> = Kind::spawnable(1).collect();
        assert_eq!(first, [Kind::Rat, Kind::Slime]);
        let deep: Vec<Kind> = Kind::spawnable(8).collect();
        assert_eq!(deep, [Kind::Rat, Kind::Slime, Kind::Goblin, Kind::Skeleton, Kind::Gloamwing, Kind::Cragback]);
        for m in &MONSTERS {
            assert_eq!(m.boss.is_some(), m.scale >= 1.4, "{}: bosses tower over everyone else", m.id);
            if let Some(s) = m.spawn {
                assert!(s.weight > 0 && m.boss.is_none(), "{}", m.id);
            }
        }
    }

    #[test]
    fn water_creatures_are_set_in_lakes_and_never_in_the_general_pool() {
        for m in &MONSTERS {
            assert_eq!(m.traits.shock.is_some() || m.lair.is_some(), m.traits.swims.is_some(), "{}", m.id);
            let Some(lair) = m.lair else { continue };
            assert!(m.spawn.is_none(), "{}: lairs are not in the general pool", m.id);
            assert_eq!(m.native_depth(), Some(lair.min_depth));
            assert!(lair.min_depth > LAST_CRYPT, "{}: lakes of worked stone are too shallow", m.id);
            assert!(lair.often >= lair.seldom && lair.until >= lair.min_depth, "{}", m.id);
        }
    }

    #[test]
    fn the_depth_bands_run_from_the_first_level_down() {
        assert_eq!(BANDS[0].0, 1);
        assert!(BANDS.windows(2).all(|w| w[0].0 < w[1].0), "bands must go deeper one after another");
        for (first, theme) in BANDS {
            assert!(!matches!(theme.def().layout, Layout::Town), "{} is in the dungeon", theme.id());
            assert_eq!(Theme::for_depth(first), theme);
            assert_ne!(Theme::for_depth(first - 1), theme);
            assert_eq!(theme.first_depth(), Some(first));
        }
        assert_eq!(Theme::for_depth(0), Theme::Town);
        assert_eq!(Theme::for_depth(-3), Theme::Town);
        assert!(matches!(Theme::Town.def().layout, Layout::Town));
        // The abbey stair reaches down through the worked stone, and no further.
        for depth in 1..=LAST_CRYPT {
            assert!(!Theme::for_depth(depth).is_cave(), "depth {depth} should be worked stone");
        }
        assert!(Theme::for_depth(LAST_CRYPT + 1).is_cave());
    }

    #[test]
    fn themes_are_complete() {
        for t in &THEMES {
            match (&t.layout, &t.furnish) {
                (Layout::Rooms(_), Furnish::Rooms { styles, graves }) => {
                    assert!((0.0..=1.0).contains(graves), "{}", t.id);
                    assert!(styles.iter().all(|s| s.1 > 0) && !styles.is_empty(), "{}", t.id);
                }
                (Layout::Caves(_), Furnish::Ground { scatter, .. }) => {
                    assert!(scatter.iter().all(|&(d, p)| d != Decor::None && (0.0..=1.0).contains(&p)), "{}", t.id);
                }
                (Layout::Town, Furnish::Nothing) => {}
                _ => panic!("{}: its furnishing doesn't suit its layout", t.id),
            }
            // Every depth but a theme's first needs a tip to show, and its first a hint or a fixed sign.
            assert!(t.signs.fixed.is_some() || t.signs.first.is_some() || t.id == "town", "{}", t.id);
        }
    }

    #[test]
    fn dressings_use_props_that_suit_them() {
        let parts = DRESSINGS.iter().flat_map(|d| d.parts.iter().map(move |p| (d.id, p)));
        let haunted = HAUNTS
            .iter()
            .flat_map(|h| [h.graves, h.in_room, h.in_lair, h.always].into_iter().flatten().map(move |p| (h.id, p)));
        for (id, part) in parts.chain(haunted) {
            for decor in part.decors() {
                assert_eq!(decor.def().form.on_wall(), part.hangs(), "{id}: {} is in the wrong place", decor.id());
                assert!(decor != Decor::None, "{id} lays nothing");
            }
        }
    }

    #[test]
    fn every_haunt_has_a_keeper_and_a_look() {
        for haunt in Haunt::all() {
            assert_eq!(Haunt::from_id(haunt.id()), Some(haunt));
            let keepers = MONSTERS.iter().filter(|m| m.haunt == Some(haunt)).count();
            assert_eq!(keepers, 1, "{} needs exactly one keeper", haunt.id());
            assert_eq!(Kind::keeper(haunt).haunt(), Some(haunt));
            assert!(haunt.def().marks().next().is_some(), "{} gives nothing away", haunt.id());
        }
        let all = [
            (Haunt::Rats, "rats"),
            (Haunt::Slimes, "slimes"),
            (Haunt::Goblins, "goblins"),
            (Haunt::Dead, "dead"),
            (Haunt::Bats, "bats"),
            (Haunt::Crawlers, "crawlers"),
        ];
        assert_eq!(all.len(), HAUNTS.len());
        for (haunt, id) in all {
            assert_eq!(haunt.id(), id);
        }
        assert_eq!(serde_json::to_string(&Haunt::Dead).unwrap(), "\"dead\"");
        // What the themes furnish with haunts exists: every one is dressed somewhere.
        let mut used = Vec::new();
        for t in &THEMES {
            match &t.furnish {
                Furnish::Rooms { styles, .. } => used.extend(styles.iter().filter_map(|&(s, _)| match s {
                    Style::Haunt(h) => Some(h),
                    Style::Dress(_) => None,
                })),
                Furnish::Ground { lairs: Some(l), .. } => used.extend(l.kinds.iter().map(|k| k.0)),
                _ => {}
            }
        }
        for haunt in Haunt::all() {
            assert!(used.contains(&haunt), "no theme furnishes {} anywhere", haunt.id());
        }
    }

    #[test]
    fn the_quest_fits_the_dungeon() {
        let boss = &QUEST.boss;
        assert!(boss.monster.stats().boss.is_some() && boss.monster.stats().spawn.is_none());
        assert!(!Theme::for_depth(boss.depth).is_cave(), "the boss's hall is cut into worked stone");
        assert!(boss.hall.size.min_element() > 2 * boss.hall.pillars + 1, "the hall's pillars need room");
        let [a, b, c] = QUEST.milestones();
        assert!(a != b && b != c && a != c);
    }

    #[test]
    fn every_townsperson_has_a_home_in_the_town() {
        for person in &townsfolk::ALL {
            assert_eq!(TOWN.homes.iter().filter(|h| h.0 == person.id).count(), 1, "{} needs one home", person.name);
        }
        assert_eq!(TOWN.homes.len(), townsfolk::ALL.len());
        for house in TOWN.houses {
            if let Some((at, sprite)) = house.sign {
                assert!(sprite < COUNT, "a sign needs a sprite");
                assert!(at.cmpge(house.min).all() && at.cmple(house.max).all(), "a sign hangs on its own house");
            }
        }
        // Every restoration changes something in the town, and each fixture stands on the map.
        for fixture in TOWN.fixtures {
            assert!(!fixture.at.is_empty() && fixture.undone != fixture.done);
            for &p in fixture.at {
                assert!(p.cmpgt(IVec2::ZERO).all() && p.cmplt(TOWN.size).all(), "{p} is off the map");
            }
        }
        for info in &restore::ALL {
            assert!(TOWN.fixtures.iter().any(|f| f.by == info.which), "{} changes nothing", info.name);
        }
        // The furniture stands on boards or flagstones inside walls.
        for step in TOWN.furnishings {
            let tiles: &[(i32, i32)] = match step {
                Furnishing::Lay(_, at) | Furnishing::Worn { at, .. } => at,
                Furnishing::Hang(..) | Furnishing::Scatter { .. } => continue,
            };
            for &(x, y) in tiles {
                assert!(x > 0 && y > 0 && x < TOWN.size.x && y < TOWN.size.y, "({x}, {y}) is off the map");
            }
        }
    }
}
