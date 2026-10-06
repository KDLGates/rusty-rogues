//! Player-facing prose: the setting, the tutorial, the control legend, and the
//! signs painted into the darkness at the start of each level.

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
     recover drives them back a step.",
    "Your descent begins in Hollowmere. Walk into townsfolk to talk to them; Mara the \
     provisioner sells potions and better weapons and armor for the gold you bring back, and \
     Bram at the tavern hears every rumour. The \
     stair in the ruined abbey leads down. On every level a ladder climbs to the one above, and a \
     rope beside it climbs straight back to town; the abbey stair returns you to the deepest crypt \
     you've reached. Levels stay as you left them.",
    "Each floor's stairs lie far from where you arrive. Walk over gold and potions to pick \
     them up, and press Q to drink a potion. Drinking takes a full second in which you can't move \
     or fight, so find an opening first. Shallow water slows anyone who wades through it. \
     Kills earn experience; every level-up restores your health and makes you stronger. \
     The crypts give way to caverns as you descend, and the monsters grow tougher on every floor.",
    "Cold braziers stand against the walls of side rooms, off the straight way to the stairs. \
     Stand beside one and press Space to kneel and light it: it takes a second, and a blow \
     breaks it. A lit brazier stays lit, and skeletons in its light take extra damage from \
     every blow. Light every brazier on a level and the stair down shows on your map, and \
     you recover a little health. In the Black Hollows, cracks in the floor glow, blink and \
     then flare, burning anyone standing on them: watch them, and step clear.",
];

/// Shown at the end of How to Play. ElevenLabs' free plan requires this attribution.
pub const CREDITS: &[&str] = &["Sound effects and ambience created with ElevenLabs (elevenlabs.io)."];

/// (keys, action) pairs for the control legend.
pub const CONTROLS: &[(&str, &str)] = &[
    ("WASD / arrows / numpad", "Move (hold two keys for diagonals)"),
    ("Walk into a monster", "Attack"),
    ("Walk into a person", "Talk"),
    ("Q", "Drink a healing potion"),
    ("Space / Enter / E", "Use stairs, ladder or rope; kneel to light a brazier"),
    ("+ / -  or  mouse wheel", "Zoom"),
    ("M / Tab", "Toggle minimap"),
    ("F11", "Toggle fullscreen"),
    ("F12", "Save a screenshot"),
    ("R", "New run (after death)"),
    ("Esc", "Menu, and Save & Quit"),
];

const TIPS: &[[&str; 2]] = &[
    ["Shallow water slows", "everyone who wades in."],
    ["Fight in corridors so foes", "come at you one at a time."],
    ["Press Q to drink a potion", "and recover 40% of your health."],
    ["Levelling up fully", "restores your health."],
    ["Break line of sight and", "pursuers soon lose your trail."],
    ["Patrols grow wary of any", "door you leave standing open."],
    ["Light a level's braziers to", "reveal its stair and heal a little."],
    ["Skeletons burn worse in", "the light of a lit brazier."],
    ["Cracks that blink in the Hollows", "flare next: step off them."],
    ["The deeper you go,", "the tougher they get."],
];

/// The card shown when the lamplighter rings the great bell: a title, then lines.
pub const ENDING: &[&str] = &[
    "THE BELL RINGS AGAIN",
    "For the first time since that winter, Hollowmere hears its voice.",
    "Your lamp still burns, and the Underkeep is still below.",
];

/// The banner as the Warden falls.
pub const WARDEN_FALLEN: &[&str] = &["LAID TO REST", "The Warden will not rise again"];
/// The banner on taking up the clapper, and the reminder in the HUD while it is carried.
pub const CLAPPER_FOUND: &[&str] =
    &["THE BELL'S CLAPPER", "Carry it home to the bell tower in Hollowmere", "and ring the great bell"];
pub const CLAPPER_CARRIED: &str = "Clapper: ring the bell";

/// The sign on the Warden's level, while the Warden still stands.
pub const WARDEN_SIGN: &[&str] = &["THE WARDEN'S DOOR", "Something keeps the stair down", "It will not let you pass"];

/// Lines painted into the void near the start of a level: a title, then a hint.
/// The sign on climbing into the belfry.
pub const BELFRY_SIGN: [&str; 2] = ["THE BELFRY", "The great bell hangs here"];

pub fn level_sign(depth: i32, theme: &str) -> Vec<String> {
    let fixed: &[&str] = match depth {
        ..=0 => &[
            "HOLLOWMERE",
            "WASD or arrows to move",
            "Walk into people to talk",
            "The abbey stair lies north",
            "Esc for menu and help",
        ],
        1 => &[TITLE, "Walk into foes to attack", "The rope here climbs to town"],
        _ => &[],
    };
    if !fixed.is_empty() {
        return fixed.iter().map(|l| l.to_string()).collect();
    }
    // The first level of each new band says what lies ahead; the rest give tips.
    let hint = match depth {
        2 => ["The wardens' dead lie here,", "and not all of them rest."],
        4 => ["Bones stacked to the roof.", "The last of the stonework."],
        6 => ["The dressed stone ends.", "Below it, only wet rock."],
        7 => ["Black water fills the deep.", "It slows all who wade in."],
        8 => ["No map reaches this far.", "Your torch is all there is."],
        _ => TIPS[(depth as usize - 2) % TIPS.len()],
    };
    vec![format!("DEPTH {depth}: THE {}", theme.to_uppercase()), hint[0].into(), hint[1].into()]
}
