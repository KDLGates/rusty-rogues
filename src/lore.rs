//! Player-facing prose: the setting, the tutorial, the control legend, and the
//! signs painted into the darkness at the start of each level.

use crate::content::themes::Theme;
use crate::game::Role;
use crate::notebook::{Feat, Hint};

/// The game's name, shown as the menu title and window title.
pub const GAME_NAME: &str = "Rusty Rogues";

/// The dungeon's name in the story.
pub const TITLE: &str = "THE UNDERKEEP";

pub const SETTING: &[&str] = &[
    "Beneath the abandoned abbey of Hollowmere lies the Underkeep: a crypt carved by a \
     forgotten order of grave-wardens, and below it, caverns no map has ever reached. One \
     winter the abbey bells stopped ringing. Since then the wardens' dead have stirred in \
     their niches, and older things have crept up out of the deep to join them.",
    "You are the last lamplighter of Hollowmere, and your torch is the only light down here. \
     Take the stairs ever downward and see how deep you can go before the dark takes you.",
];

pub const TUTORIAL: &[&str] = &[
    "Everything happens in real time: monsters don't wait for your move. Hold a direction to \
     walk, and walk into a monster to attack it. Every swing needs a moment to recover, so \
     pick your fights, and use corridors to face one foe at a time. Monsters draw back and \
     glow before they strike: step off your tile and the blow misses, and a hit while they \
     recover drives them back a step. Press F to raise your lamp in a flare that throws \
     everything next to you back a step, staggers it and breaks any blow it was winding up; it \
     takes a long while to gutter back, so save it for a bad moment. A foe shoved into a wall \
     takes 2 damage and reels longer, one shoved into another is staggered with it, and one \
     shoved into water is slowed.",
    "Your descent begins in Hollowmere. Walk into townsfolk to talk to them; Mara the \
     provisioner sells potions and better weapons and armor for the gold you bring back, and \
     Bram at the tavern hears every rumour, and Brother Edric at the abbey takes gold to mend \
     Hollowmere: what is mended stays mended in every run after. The \
     stair in the ruined abbey leads down. On every level a ladder climbs to the one above, and a \
     rope beside it climbs straight back to town, up through the old well by the crossroads. Climb back down the \
     well to return to the deepest level you've reached; the abbey stair always leads to the \
     first. Levels stay as you left them.",
    "Each floor's stairs lie far from where you arrive. Walk over gold and potions to pick \
     them up, and press Q to drink a potion; you can carry only five. Drinking takes a full second in which you can't move \
     or fight, so find an opening first, and the next must wait until the last has settled (eight seconds). Shallow water slows anyone who wades through it. \
     Kills earn experience; every level-up restores your health and makes you stronger. \
     The crypts give way to caverns as you descend, and the monsters grow tougher on every floor.",
    "Cold braziers stand against the walls of side rooms, off the straight way to the stairs. \
     Stand beside one and press Space to kneel and light it: it takes a second, and a blow \
     breaks it. A lit brazier stays lit, and skeletons in its light take extra damage from \
     every blow. Light every brazier on a level and the stair down shows on your map, and \
     you recover a little health. In the Black Hollows, cracks in the floor glow, blink and \
     then flare, burning anyone standing on them: watch them, and step clear.",
    "Rare curios lie among the gold in some monster closets, and behind cracked stretches of crypt \
     wall: strike one three times and it crumbles. A curio is never sold, and each bends one rule \
     for whoever carries it. Carry up to three; with a full pouch, press 1, 2 or 3 to leave that \
     one behind for the curio underfoot, or step away to leave it be. Press T to read what each one \
     does, or to put one down. A few are cursed: stronger, at a cost, and yours to the end of the run \
     once you choose to take them.",
];

/// What the trinkets page and the offer of a cursed curio say of every such one.
pub const CURSED: &str = "Cursed: once taken, it stays with you for the whole run.";
/// The trinkets page before any have been met.
pub const NO_TRINKETS: &str =
    "You haven't come across any trinkets yet. Look in monster closets and behind cracked walls.";

/// Shown at the end of How to Play. ElevenLabs' free plan requires this attribution.
pub const CREDITS: &[&str] = &[
    "Sound effects and ambience created with ElevenLabs (elevenlabs.io).",
    "Music played on recordings by Versilian Studios (VSCO 2 CE) and the FreePats project.",
];

/// (keys, action) pairs for the control legend.
pub const CONTROLS: &[(&str, &str)] = &[
    ("WASD / arrows / numpad", "Move (hold two keys for diagonals)"),
    ("Walk into a monster", "Attack"),
    ("Walk into a person", "Talk"),
    ("Q", "Drink a healing potion"),
    ("1 / 2 / 3", "Full pouch: leave that curio for the one underfoot"),
    ("T", "Trinkets: what each does, and put one down"),
    ("F", "Lamp flare: drive back what's next to you (long wait)"),
    ("Space / Enter / E", "Stairs, ladder or rope; light a brazier; take a curio"),
    ("+ / -  or  mouse wheel", "Zoom"),
    ("M / Tab", "Toggle minimap"),
    ("F11", "Toggle fullscreen"),
    ("F12", "Save a screenshot"),
    ("R", "New run (after death)"),
    ("Esc", "Menu, and Save & Quit"),
    ("Gamepad", "Plug one in to see its buttons here"),
];

/// The same legend for a gamepad, named by position as on an Xbox pad.
pub const PAD_CONTROLS: &[(&str, &str)] = &[
    ("Left stick / D-pad", "Move (diagonals too), attack, talk"),
    ("A", "Use stairs, ladder or rope; take a curio; choose"),
    ("X", "Drink a healing potion"),
    ("Y", "Lamp flare: drive back what's next to you (long wait)"),
    ("B", "Back, in menus and talk"),
    ("LB / RB", "Zoom out / in"),
    ("Back / Select", "Toggle minimap"),
    ("Start", "Menu, and Save & Quit"),
    ("A (after death)", "New run"),
];

const TIPS: &[[&str; 2]] = &[
    ["Shallow water slows", "everyone who wades in."],
    ["Fight in corridors so foes", "come at you one at a time."],
    ["Press Q to drink a potion: 40% of", "your health, up to 32, then wait 8s."],
    ["Press F to raise a flare that", "drives back and staggers what's near."],
    ["Shove a foe into a wall for", "extra damage, or into another foe."],
    ["Levelling up fully", "restores your health."],
    ["Break line of sight and", "pursuers soon lose your trail."],
    ["Patrols grow wary of any", "door you leave standing open."],
    ["Light a level's braziers to", "reveal its stair and heal a little."],
    ["Skeletons burn worse in", "the light of a lit brazier."],
    ["Cracks that blink in the Hollows", "flare next: step off them."],
    ["The deeper you go,", "the tougher they get."],
    ["Cracked walls give way", "to three hard blows."],
    ["Walk into a chest to open it.", "Goblins like to hoard them."],
    ["A rare lamp oil from a chest", "changes what your flare does."],
];

/// The card shown when the lamplighter rings the great bell: a title, then lines.
pub const ENDING: &[&str] = &[
    "ACT I IS FINISHED",
    "For the first time since that winter, Hollowmere hears its bell.",
    "The road on is not open yet. Below the well the water has drained: dig as deep as you dare.",
];

/// The banner as the Warden falls.
pub const WARDEN_FALLEN: &[&str] = &["LAID TO REST", "The Warden will not rise again"];
/// The banner on taking up the clapper, and the reminder in the HUD while it is carried.
pub const CLAPPER_FOUND: &[&str] =
    &["THE BELL'S CLAPPER", "Carry it home to the bell tower in Hollowmere", "and ring the great bell"];
pub const CLAPPER_CARRIED: &str = "Clapper: ring the bell";

/// Log lines of the Warden's story: trying its stair, laying it to rest, what falls from its robes.
pub const WARDEN_BLOCKS: &str = "The Warden keeps this stair. It will not let you pass.";
pub const WARDEN_LAID_TO_REST: &str = "The Warden is laid to rest.";
pub const WARDEN_DROP: &str = "The bell's clapper falls from its robes and goes clanging away down the stair.";
pub const CLAPPER_TAKEN: &str = "You take up the clapper of the great bell. Brother Edric will want to see it.";
/// What the Warden's chain and cleave say when they land.
pub const WARDEN_CHAINED: &str = "The Warden's chain catches you and drags you in!";
pub const WARDEN_CLEAVED: &str = "The Warden's chain cleaves into you and throws you back!";
/// Log line when an eel's shock catches someone wading.
pub const EEL_SHOCKED: &str = "The eel's shock jolts through the water!";
pub const SLAG_SPLASHED: &str = "Molten slag splashes over you!";
pub const SAC_LAID: &str = "The hollow-mother heaves out an egg-sac.";
pub const SAC_HATCHED: &str = "An egg-sac splits, and mites pour out!";

/// The sign on the Warden's level, while the Warden still stands.
pub const WARDEN_SIGN: &[&str] = &["THE WARDEN'S DOOR", "Something keeps the stair down", "It will not let you pass"];

/// The sign on climbing into the belfry.
pub const BELFRY_SIGN: [&str; 2] = ["THE BELFRY", "The great bell hangs here"];

/// The signs painted into the darkness where the player arrives: a title, then
/// lines. Each theme says in `content::themes` which of these it uses.
pub const SIGN_TOWN: &[&str] =
    &["HOLLOWMERE", "WASD or arrows to move", "Walk into people to talk", "The abbey stair lies north"];
pub const SIGN_UNDERCROFT: &[&str] =
    &[TITLE, "Walk into foes to attack", "Space by a cold brazier lights it", "The rope here climbs to town"];

/// The first level of each new band says what lies ahead.
pub const HINT_CRYPT: [&str; 2] = ["The wardens' dead lie here,", "and not all of them rest."];
pub const HINT_OSSUARY: [&str; 2] = ["Bones stacked to the roof.", "The last of the stonework."];
pub const HINT_CAVERNS: [&str; 2] = ["The dressed stone ends.", "Below it, only wet rock."];
pub const HINT_DROWNED: [&str; 2] = ["Black water fills the deep.", "It slows all who wade in."];
pub const HINT_HOLLOWS: [&str; 2] = ["No map reaches this far.", "Your torch is all there is."];

/// The lines painted into the void near where the player arrives on `depth`:
/// the theme's fixed sign if it has one, else a title and the hint for the first
/// level of a band or a tip for the rest.
pub fn level_sign(depth: i32) -> Vec<String> {
    let theme = Theme::for_depth(depth);
    let def = theme.def();
    if let Some(fixed) = def.signs.fixed {
        return fixed.iter().map(|l| l.to_string()).collect();
    }
    let hint = match def.signs.first {
        Some(hint) if theme.first_depth() == Some(depth) => hint,
        _ => TIPS[(depth as usize).saturating_sub(2) % TIPS.len()],
    };
    vec![format!("DEPTH {depth}: THE {}", def.name.to_uppercase()), hint[0].into(), hint[1].into()]
}

/// Edric's entry for one kind of creature in his records (see `records.rs`). The
/// entry opens with the first kill, the creature's numbers after 10, and `note`
/// after 100. The creature is named by `id`, its lowercase `Kind` name. Where the
/// wardens knew nothing of a creature, `note` is Edric's own line in the margin.
pub struct BeastEntry {
    pub id: &'static str,
    pub name: &'static str,
    pub entry: &'static str,
    /// Who wrote `note`, and the note itself; none for creatures that can't be slain 100 times.
    pub note: Option<(&'static str, &'static str)>,
}

const WARDENS_NOTES: &str = "From the wardens' notes";
const EDRIC_MARGIN: &str = "Edric, in the margin";

pub const BESTIARY: &[BeastEntry] = &[
    BeastEntry {
        id: "rat",
        name: "Rat",
        entry: "Rats came into the cellars with the grain, long before the dead stirred. They are small and \
                quick and they bite at once, and the old ones in the deep halls bite harder than you would \
                think. Wren swears they hoard gold, and it is true that they carry some.",
        note: Some((WARDENS_NOTES, "Rats foul the lamp oil. Keep it sealed, and count the jars at dusk.")),
    },
    BeastEntry {
        id: "slime",
        name: "Slime",
        entry: "A green, slow thing that gathers where the damp stands. It is tougher than it looks, and it \
                draws back a long while before it strikes. Step aside and you will always have the time.",
        note: Some((
            WARDENS_NOTES,
            "Damp in the lower stair again. Scrape the walls before the thaw, or the green will take the steps.",
        )),
    },
    BeastEntry {
        id: "goblin",
        name: "Goblin",
        entry: "A crooked, sharp-eyed creature of the lower halls, quick to strike and hard to shake. I do not \
                know where they came from. They were not here in my youth.",
        note: Some((
            EDRIC_MARGIN,
            "The wardens left no word of them. If they ever met one, they did not write it down.",
        )),
    },
    BeastEntry {
        id: "skeleton",
        name: "Skeleton",
        entry: "One of the wardens' own charges, risen from its niche. It is slow to start and it hits hard, so \
                do not let it find you standing. Be sorry for it if you can, and fight it if you must.",
        note: Some((
            WARDENS_NOTES,
            "If a charge rises, do not argue with it. Lead it back to its niche and say the evening prayer \
             over it again.",
        )),
    },
    BeastEntry {
        id: "gloamwing",
        name: "Gloamwing",
        entry: "A big, pale bat of the cave country, from below the stonework. It bites and darts back out of \
                reach, so strike it as it comes in, not as it leaves.",
        note: Some((
            EDRIC_MARGIN,
            "The wardens' records end where the stonework does. This line is mine, and I have only your word \
             for it.",
        )),
    },
    BeastEntry {
        id: "cragback",
        name: "Cragback",
        entry: "A slow, hulking crawler of the deep caverns. Its shell of stone turns aside the weakest blows, \
                and it hits very hard. Do not trade blows with it. Make each one count.",
        note: Some((
            EDRIC_MARGIN,
            "Of this one the wardens knew nothing. What I know of it, I have from you, lamplighter.",
        )),
    },
    BeastEntry {
        id: "warden",
        name: "The Warden",
        entry: "The last guardian of the crypts, laid to rest at the stair in the Ossuary's last hall. It \
                swung its chain and gave no ground. It will not rise again, and I am glad of it.",
        note: None,
    },
];

/// A torn page of the wardens' records, found at a shrine. It turns up on the
/// depths `from..=to`, and goes into Edric's records once it is found.
pub struct TornPage {
    pub id: &'static str,
    pub title: &'static str,
    pub from: i32,
    pub to: i32,
    pub text: &'static str,
}

pub const TORN_PAGES: &[TornPage] = &[
    TornPage {
        id: "cellar-candles",
        title: "The cellar candles",
        from: 1,
        to: 2,
        text: "Lit the cellar candles at dusk and snuffed them at dawn. Oil is dear this winter. The dead do \
               not like the dark, so we pay it.",
    },
    TornPage {
        id: "lower-store",
        title: "The lower store",
        from: 1,
        to: 2,
        text: "Candles, forty. Oil, six jars. Chalk, one box. Keys, three: the cellar, the long hall and the shrine.",
    },
    TornPage {
        id: "youngest-brother",
        title: "The youngest brother",
        from: 1,
        to: 3,
        text: "The youngest of us walked the lower halls with the lamp tonight and brought it back burning. That \
               is the whole of the work.",
    },
    TornPage {
        id: "sealing-a-niche",
        title: "On sealing a niche",
        from: 2,
        to: 3,
        text: "A niche is sealed with lime and a name. Cut the name deep. The lime will not hold, but the name will.",
    },
    TornPage {
        id: "long-dusk",
        title: "The long dusk",
        from: 2,
        to: 5,
        text: "Walked the long hall while the bell sounded behind me. The dead lie quieter on a good night, and \
               every night was a good night.",
    },
    TornPage {
        id: "slab-hall",
        title: "The slab hall",
        from: 3,
        to: 4,
        text: "Swept the slab hall, all forty slabs. Dust lay thick on every one, which is how it should be.",
    },
    TornPage {
        id: "third-shelf",
        title: "The third shelf",
        from: 4,
        to: 5,
        text: "Counted the skulls on the third shelf at the turn of the season. The number was the same as last \
               season, as it should be.",
    },
    TornPage {
        id: "where-the-stone-ends",
        title: "Where the stone ends",
        from: 4,
        to: 5,
        text: "The ossuary is the last of our stonework. Below it the rock is not ours, and we have not dug there.",
    },
];

/// Kills of one kind before Edric writes its entry's numbers, and the wardens' note.
pub const KILLS_FOR_NUMBERS: u32 = 10;
pub const KILLS_FOR_NOTE: u32 = 100;

/// The one-line tip shown the first time its moment comes up (see `notebook::Hint`).
pub fn hint_text(hint: Hint) -> &'static str {
    match hint {
        Hint::WindUp => "Step aside when it draws back. A blow that finds no one leaves it open.",
        Hint::Opening => "A missed blow leaves it open. Strike now: the first blow in lands double.",
        Hint::Chain => "Step off the line before the chain lands, or it drags you to the Warden's feet.",
        Hint::Mail => "Its mail turns your blows. Stand behind a pillar and let its chain pull the stone down on it.",
        Hint::Water => "Shallow water slows anyone who wades through it, foes as well as you.",
        Hint::Door => "A shut door takes a moment to heave open, and whatever hunts you will open it too.",
        Hint::Closet => {
            "A pack lay in wait there, sitting on its gold. Watch for dust sifting from a wall, and listen."
        }
        Hint::Faint => "Press Q to drink a potion, but you can't move or fight while you drink.",
        Hint::Trinket => "Press T to read what your trinkets do, or to put one down.",
    }
}

/// A feat's name and what it asks (see `notebook::Feat`).
pub fn feat_text(feat: Feat) -> (&'static str, &'static str) {
    match feat {
        Feat::PlainCloth => ("Plain Cloth", "Ring the great bell without ever buying armour."),
        Feat::CleanDoorway => ("Clean Doorway", "Clear a monster closet without being struck."),
        Feat::DryDescent => ("Dry Descent", "Reach depth 10 without drinking a potion."),
    }
}

/// The feat banner's second line.
/// Floats over the first blow into an opening, which lands double.
pub const OPENING_STRUCK: &str = "Opening!";
/// Floats over the first blow on a sleeper, which lands double too.
pub const SLEEPER_STRUCK: &str = "Unaware!";

/// Floats over a lookout as it begins to call, and as it is stopped.
pub const CALLING: &str = "calling!";
pub const CALL_CUT: &str = "cut short!";
/// Floats over a creature running for help.
pub const RUNNING: &str = "flees!";
pub const CALL_ANSWERED: &str = "The call is answered. More of them are coming.";
pub const HELP_FETCHED: &str = "Help has been found, and it is on its way to you.";
pub const SLEEPERS_WAKE: &str = "The sleepers wake!";

/// What can be made out from the ladder of a pack with a creature in this role, if anything.
pub fn pack_heard(role: Role) -> Option<&'static str> {
    match role {
        Role::Rival(_) => Some("Snarling ahead. They are busy with each other."),
        Role::Lookout => Some("Something keeps watch here for the rest."),
        Role::Craven => Some("A pack prowls here, and one of them hangs back."),
        Role::Sleeper => Some("Slow breathing in the dark. A pack sleeps here."),
        Role::Runner | Role::Plain => None,
    }
}

// The duties of the wardens' round (see `content::duties`): told on coming to the floor, and the journal's advice.
pub const DUTY_BRAZIERS_TOLD: &str = "The wardens lit these cellars every night. Their braziers stand cold.";
pub const DUTY_BRAZIERS_HOW: &str = "Stand beside each brazier and press Space to kneel and light it. The last one \
                                     shows the way down.";
/// Lighting one shows where the next stands.
pub const DUTY_BRAZIERS_NEXT: &str = "Its light finds another, still cold. The place is on your map.";
pub const DUTY_RETURN_TOLD: &str = "Slow, dragging steps. One of the dead is out of his niche.";
pub const DUTY_RETURN_HOW: &str = "He can't be put down by force: he only gets up again. Let him follow your lamp to the \
                                   empty niche with a name over it, step aside, and kneel by him when he stands in it. \
                                   Or leave him walking, and mind your back.";
pub const DUTY_KEY_TOLD: &str =
    "The stair down is barred. The Warden's key is somewhere far off on this floor, among sleeping bones.";
pub const DUTY_KEY_HOW: &str = "Find the key at the far end of the hall of bones and pick it up, then get to the stair: \
    the bone heaps get up, nearest first. Or stand on the barred stair and press Space again and again to beat it open.";
pub const DUTY_KEY_TAKEN: &str = "The key comes off its hook. Behind you, bone scrapes on stone.";
pub const DUTY_BAR_BLOW: &str = "Iron rings. Something in the bones stirs.";
pub const DUTY_BAR_BROKEN: &str = "The last bar gives way.";
pub const DUTY_BARRED: &str = "The grate is barred. Strike it (Space) or find the key.";
pub const DUTY_SLUICE_TOLD: &str =
    "Black water lies over half the floor. The wardens left two iron wheels to drain it.";
pub const DUTY_SLUICE_HOW: &str = "Find each iron wheel, stand beside it and press Space to kneel and turn it. Each one \
    lowers the water on its half of the floor.";
pub const DUTY_SLUICE_TURNED: &str = "The wheel groans round. Somewhere below, water starts to run.";
pub const WARDEN_BREAKS_PILLAR: &str = "The chain drags a pillar down on the Warden.";
pub const WARDEN_MAIL_SPLIT: &str = "The last pillar is down and the Warden's mail is split. Your blows bite now.";
/// Floated over the Warden: a blow its mail shrugged off, and a pillar landing on it.
pub const MAIL_TURNS: &str = "turned";
pub const PILLAR_CRUSHES: &str = "Crushed!";
pub const WARDEN_BERSERK: &str = "The Warden goes berserk and tears the hall down around you!";
pub const WARDEN_RUBBLE: &str = "Falling stone catches you!";
pub const BERSERK: &str = "Berserk!";
pub const BERSERK_ADVICE: &str = "It is tearing the hall down. Get out from under the red stone.";
/// Under the Warden's health bar, while any pillar of its hall stands.
pub const PILLARS_ADVICE: &str = "Its mail turns blows. Bring the pillars down on it.";
pub const WARDEN_NOT_ALONE: &str = "What you left undone waits beside the Warden.";
pub const CLAPPER_LIFTED: &str =
    "You get both arms round the clapper. You can't fight like this. [Space] sets it down.";
pub const CLAPPER_HANDS_FULL: &str = "Your hands are full. [Space] sets the clapper down.";
pub const CLAPPER_TOO_HEAVY: &str = "It is far too heavy to climb with. It goes the only way left: down.";
pub const CLAPPER_SMASH: &str = "You bring the clapper down on it. The thud carries a long way.";
pub const CLAPPER_ROLLED: &str = "The clapper rolls into the stream and is carried off, down toward the well.";
pub const HAUL_BEGINS: &str = "You hitch the clapper to the rope. Far above, Hask calls the pull.";
pub const HAUL_FOULED: &str = "A gloamwing settles on the rope. The haul stops.";
pub const HAUL_LIGHT: &str = "Someone leans over the well with a lamp. You can see how close it is.";
pub const HAUL_DONE: &str = "It is up. After a moment the rope comes back down for you.";
pub const BELFRY_LIGHT: &str = "Far off beyond the forest, where you know of no one, a single light shows.";
pub const STAIR_FLOODED: &str =
    "The stair down is under black water. The town will not see it drained until the bell has rung.";
pub const DUTY_SEAL_TOLD: &str = "A niche stands open, and something is pushing through from behind it.";
pub const DUTY_SEAL_HOW: &str = "Stand beside the open niche and press Space to kneel and lay a course of brick. It takes \
    three, and something comes through between them.";
pub const DUTY_SEAL_COURSE: &str = "A course of brick goes in. Something squeezes past it.";
pub const DUTY_SEAL_SHUT: &str = "The last course goes in. Nothing more comes through.";
pub const DUTY_DUSK_TOLD: &str = "The long dusk: every flame here must burn at once, and they do not burn long.";
pub const DUTY_DUSK_HOW: &str =
    "Light every brazier before the first one you lit burns out. If the flames die, start again.";
pub const DUTY_DUSK_OUT: &str = "The first flame gutters, and the others go out after it.";
pub const NEWS_BRAZIERS: &str = "Candles stand in the windows along the cross street this evening.";
pub const NEWS_RETURN: &str = "Edric has read the name over the niche aloud. Someone has left flowers at the abbey.";
pub const NEWS_SLUICES: &str =
    "The water has gone from Bram's cellar too. He is moving kegs back down, being modest about it.";
pub const NEWS_KEY: &str = "Hask asks to hold the Warden's key. He weighs it a while, and gives it back.";
pub const NEWS_SEAL: &str = "Mara says the knocking under her floor has stopped. She had not mentioned it before.";
pub const NEWS_DUSK: &str = "Wren saw every window of the abbey lit, she says, and counted them twice.";
pub const NEWS_WARDEN: &str = "The town is rigging a tackle over the old well.";
pub const DUTY_KNEEL: &str = "Kneel beside him [Space]";
pub const DUTY_PAID: &str = "The round is kept on this floor, and the way down shows itself.";
pub const RESTLESS_FALLS: &str = "He falls, but the dead don't stay down. He will be up again soon.";
pub const RESTLESS_RISES: &str = "The dead man gets up.";
pub const RESTLESS_SETTLES: &str = "He knows the place. He stands in his niche. Kneel beside him and press Space.";
pub const RESTLESS_TURNS: &str = "Nobody said the prayer. He turns back to your light.";

/// Names cut over burial niches.
pub const NICHE_NAMES: &[&str] = &[
    "Wat Harrow",
    "Aldous Wray",
    "Hew Thorne",
    "Simon Garth",
    "Giles Marrow",
    "Rafe Tully",
    "Jory Penn",
    "Ansel Croft",
];

pub const FEAT_EARNED: &str = "Feat earned";

/// What the journal gives as the objective, by how far the story has got:
/// a short line, then a sentence on where to go.
pub const OBJECTIVE_DESCEND: [&str; 2] = [
    "Find what the Warden keeps",
    "The wardens' records say the Warden keeps the door. Take the abbey stair down through the crypts.",
];
pub const OBJECTIVE_WARDEN: [&str; 2] = [
    "Lay the Warden to rest",
    "It keeps the stair at depth 5. Its mail turns blows: stand behind a pillar and let its chain fell it.",
];
pub const OBJECTIVE_CLAPPER: [&str; 2] = [
    "Get the clapper to the old well",
    "It fell down the stair from the Warden's robes. Carry it to where the well comes down, at depth 7.",
];
pub const OBJECTIVE_RING_BELOW: [&str; 2] = [
    "Ring the great bell",
    "You carry the clapper. Climb back to Hollowmere, then up the bell tower west of the abbey ruin.",
];
pub const OBJECTIVE_RING: [&str; 2] =
    ["Ring the great bell", "You carry the clapper. Climb the bell tower west of the abbey ruin and pull the rope."];
pub const OBJECTIVE_DEEPER: [&str; 2] =
    ["Go deeper", "The bell has rung, but the Underkeep is still below. See how deep you can go."];

/// What the lamplighter wields and wears before buying any gear.
pub const KIT_WEAPON: &str = "Lamp-hook";
pub const KIT_ARMOR: &str = "Work Clothes";
