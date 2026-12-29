//! The people of Hollowmere, what they say, and what Mara sells.
//!
//! Each townsperson has a list of topics, each gated by a condition on the
//! player's progress. When you talk to someone, the *last* topic in their list
//! whose condition holds is used, so topics are written from earliest
//! (first visit) to latest (story milestones). A topic opens with one of a few
//! alternative greetings, then branches through its nodes via your replies.
//!
//! `{deepest}` in any line is replaced with the deepest level reached.

use crate::restore;
use crate::tileset as ts;

pub use crate::content::quest::Milestone;

/// What the dialogue system knows about the player's progress.
pub struct Progress<'a> {
    /// How many times the player has arrived in town, counting the start.
    pub visits: u32,
    pub deepest: i32,
    pub milestones: &'a [Milestone],
}

#[derive(Clone, Copy)]
pub enum When {
    /// The very start of a run.
    FirstVisit,
    /// Back in town after going below.
    Returning,
    /// Has reached at least this depth.
    Deepest(i32),
    Milestone(Milestone),
}

impl When {
    pub fn holds(self, p: &Progress) -> bool {
        match self {
            When::FirstVisit => p.visits <= 1,
            When::Returning => p.visits > 1,
            When::Deepest(d) => p.deepest >= d,
            When::Milestone(m) => p.milestones.contains(&m),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Goto {
    Node(usize),
    Shop,
    /// Hask's bounty: what he has posted, taking it up, collecting for it.
    Bounty,
    Accept,
    Collect,
    /// The window for giving gold to Hollowmere's restoration.
    Fund,
    /// What they make of the town now, picked from the restorations done.
    Remark,
    End,
}

pub struct Choice {
    pub label: &'static str,
    pub goto: Goto,
}

pub struct Node {
    pub text: &'static str,
    /// No choices means a single "Continue" that ends the conversation.
    pub choices: &'static [Choice],
}

pub struct Topic {
    pub when: When,
    /// Alternative opening lines; one is picked at random.
    pub greetings: &'static [&'static str],
    pub choices: &'static [Choice],
    /// Follow-up nodes reached through `Goto::Node`.
    pub nodes: &'static [Node],
}

pub struct Townsperson {
    /// Stable name, which `content::town` keys their home on.
    pub id: &'static str,
    pub name: &'static str,
    pub role: &'static str,
    pub sprite: usize,
    /// Their face in a conversation: a PNG, painted by `tools/paint_portraits.py`.
    pub portrait: &'static [u8],
    /// How far they shuffle from home, in tiles (0 = stays put). Anyone with
    /// something to say stays within a step of home and holds still while the
    /// player is near, so nobody has to be chased down for a word.
    pub wander: i32,
    /// Takes the town's gifts: a way to give to the restoration is among their replies.
    pub keeps_fund: bool,
    /// What they make of each restoration, once it is done, in `restore::ALL` order.
    pub remarks: [&'static str; restore::COUNT],
    pub topics: &'static [Topic],
}

impl Townsperson {
    /// Index of the topic to use given the player's progress.
    pub fn topic_for(&self, p: &Progress) -> usize {
        self.topics.iter().rposition(|t| t.when.holds(p)).unwrap_or(0)
    }
}

/// Replaces `{deepest}` with the deepest level reached.
pub fn fill(text: &str, deepest: i32) -> String {
    text.replace("{deepest}", &deepest.to_string())
}

const fn choice(label: &'static str, goto: Goto) -> Choice {
    Choice { label, goto }
}

pub const BYE: Choice = choice("Farewell.", Goto::End);
/// Offered by whoever keeps the fund, from the start.
pub const FUND: Choice = choice("I'd like to give to Hollowmere's restoration.", Goto::Fund);
/// Offered by everyone once anything has been restored.
pub const REMARK: Choice = choice("How does the town look to you?", Goto::Remark);
pub const MORE_REMARKS: Choice = choice("Anything else you've noticed?", Goto::Remark);
const SHOP: Choice = choice("Show me your wares.", Goto::Shop);
const WORK: Choice = choice("Any work for me, Captain?", Goto::Bounty);

/// In `Map::npc_spots` order.
pub const ALL: [Townsperson; 6] = [
    Townsperson {
        id: "mara",
        name: "Mara",
        role: "Provisioner",
        sprite: ts::SHOPKEEPER,
        portrait: include_bytes!("../assets/portraits/mara.png"),
        wander: 0,
        keeps_fund: false,
        remarks: [
            "The road's lit again, and folk can see my sign from the abbey. You've done my advertising for me, lamplighter. Free of charge, I notice.",
            "That well winch turns like butter. I've sold three buckets and a coil of rope since it was mended. Don't tell Pell the well is good for business.",
            "Red banners in the abbey again. They say it looks like a place that expects visitors. I'd hang one in the shop, if cloth weren't so dear.",
            "The tower stair was bad for business and worse for ankles. Now I can sell lamp oil to anyone who'll climb it.",
        ],
        topics: &[
            Topic {
                when: When::FirstVisit,
                greetings: &[
                    "Welcome to Hollowmere Provisions, lamplighter. Not much custom these days, so you'll have my full attention.",
                    "Ah, the new lamplighter! Come in, come in. Mind the potion crates.",
                ],
                choices: &[SHOP, choice("What do you recommend?", Goto::Node(0)), BYE],
                nodes: &[Node {
                    text: "Iron before trinkets. A good blade ends a fight before it can hurt you, and leather turns more teeth than you'd think. Bring back gold and I'll have steel for you.",
                    choices: &[SHOP, BYE],
                }],
            },
            Topic {
                when: When::Returning,
                greetings: &[
                    "Back in one piece! Come to spend whatever the dark coughed up?",
                    "There's my best customer. Well. My only customer.",
                ],
                choices: &[SHOP, choice("How's business?", Goto::Node(0)), BYE],
                nodes: &[Node {
                    text: "Slow, until you started coming back with gold in your boots. Keep it up and I can afford to keep the lamps lit.",
                    choices: &[SHOP, BYE],
                }],
            },
            Topic {
                when: When::Deepest(5),
                greetings: &[
                    "Depth {deepest}? You've been further down than anyone in living memory. Let's get you properly armoured.",
                    "Folk are starting to tell stories about you, you know. Mostly true ones.",
                ],
                choices: &[
                    SHOP,
                    choice("Any rumours?", Goto::Node(0)),
                    choice("Anything finer than steel?", Goto::Node(1)),
                    BYE,
                ],
                nodes: &[
                    Node {
                        text: "Pell swears the well's been humming at night. Brother Edric says it's the bell, calling from below. I say buy chainmail.",
                        choices: &[SHOP, BYE],
                    },
                    Node {
                        text: "A silvered blade, and plate made to the wardens' old pattern. Not cheap. Then again, neither are funerals.",
                        choices: &[SHOP, BYE],
                    },
                ],
            },
            Topic {
                when: When::Milestone(Milestone::WardenLaidToRest),
                greetings: &[
                    "The Warden, gone! Everything's half price. No, I'm joking. Fifteen percent off, from now on. For you.",
                    "The whole town's talking about the Warden. Come in, come in. Mind the crates, I'm celebrating.",
                ],
                choices: &[SHOP, BYE],
                nodes: &[],
            },
            Topic {
                when: When::Milestone(Milestone::BellRung),
                greetings: &[
                    "Did you hear it? Of course you heard it, you rang it. I've cried twice today and sold nothing.",
                    "The bell! Folk are coming out of their houses just to stand in the street and listen. Good for business, that.",
                ],
                choices: &[SHOP, BYE],
                nodes: &[],
            },
        ],
    },
    Townsperson {
        id: "edric",
        name: "Brother Edric",
        role: "Last of the abbey",
        sprite: ts::ELDER,
        portrait: include_bytes!("../assets/portraits/edric.png"),
        wander: 0,
        keeps_fund: true,
        remarks: [
            "The road to the abbey is lit again. I stood at the gate at dusk and watched the lanterns catch, one by one. It has been long since I did not walk home in the dark.",
            "The wardens drew water from that well for three hundred years. It does me good to hear the winch turn. It sounds a little like a prayer.",
            "The banners came down that winter, and I lacked the heart to hang them again. You have done it for me. The nave looks like a nave once more.",
            "The foot of the tower is clear and its stair is sound. Whenever the bell speaks again, I shall reach it without breaking my neck.",
        ],
        topics: &[
            Topic {
                when: When::FirstVisit,
                greetings: &[
                    "Peace be with you, lamplighter. The bells of the abbey rang every dusk for three hundred years, until one winter they simply stopped.",
                    "So the town has sent its lamplighter. Good. Someone must carry light where the bells no longer reach.",
                ],
                choices: &[
                    choice("What happened to the wardens?", Goto::Node(0)),
                    choice("Where is the way down?", Goto::Node(1)),
                    BYE,
                ],
                nodes: &[
                    Node {
                        text: "They guarded the dead, and the dead stayed quiet. When the bells fell silent, so did the wardens' prayers. Now their charges walk.",
                        choices: &[choice("Where is the way down?", Goto::Node(1)), BYE],
                    },
                    Node {
                        text: "The stair lies in the nave of the ruined abbey, just north of here. On every landing below you will find a rope. Climb it, and it will bring you home.",
                        choices: &[],
                    },
                ],
            },
            Topic {
                when: When::Returning,
                greetings: &[
                    "You came back. I lit a candle for you, and it seems to have worked.",
                    "Welcome home. Tell me, do the dead still keep their niches below?",
                ],
                choices: &[choice("What lies further down?", Goto::Node(0)), BYE],
                nodes: &[Node {
                    text: "Below the crypts are caverns no warden ever mapped. The abbey records speak of something the order sealed away down there. Be wary of the deep.",
                    choices: &[],
                }],
            },
            Topic {
                when: When::Deepest(2),
                greetings: &[
                    "You've walked the wardens' halls, then. Did the dead let you pass in peace?",
                    "The burial halls. My order tended them for three hundred years, and now you walk them alone.",
                ],
                choices: &[choice("What was sealed away?", Goto::Node(0)), BYE],
                nodes: &[Node {
                    text: "The records only say 'the Warden keeps the door'. I used to think it a title. Now I fear it was a promise.",
                    choices: &[],
                }],
            },
            Topic {
                when: When::Milestone(Milestone::BellClapperFound),
                greetings: &[
                    "Is that... the clapper of the great bell? Bring it to the tower. Let Hollowmere hear its voice again.",
                    "Three hundred years that iron gave the bell its voice, and you carried it up out of the dark. Bring it to the tower, lamplighter.",
                ],
                choices: &[],
                nodes: &[],
            },
            Topic {
                when: When::Milestone(Milestone::BellRung),
                greetings: &[
                    "Three hundred years it rang at dusk, and now once more. I will ring it every dusk, as the wardens did, for as long as these hands can pull.",
                    "You gave the bell back its voice, lamplighter. Whatever stirs below has heard it. Whether it listens is another matter.",
                ],
                choices: &[choice("What happens now?", Goto::Node(0)), BYE],
                nodes: &[Node {
                    text: "Now Hollowmere remembers itself. As for the dead, the records do not say. Keep your lamp lit, and we shall learn together.",
                    choices: &[],
                }],
            },
        ],
    },
    Townsperson {
        id: "hask",
        name: "Captain Hask",
        role: "Retired watch captain",
        sprite: ts::GUARD,
        portrait: include_bytes!("../assets/portraits/hask.png"),
        wander: 0,
        keeps_fund: false,
        remarks: [
            "Lanterns all the way up the road. You can see anyone coming a hundred paces off. Nothing creeps up on Hollowmere now.",
            "No garrison can do without a good winch. You mended it, so you may have the first bucket. Keep the rope dry.",
            "Banners in the nave. Colours up, even in a ruin. That's how you tell the enemy the place still has a garrison, even if it's one stubborn monk.",
            "A clear stair and a sound step, that's a watch tower. I'd post a lookout up there, if Hollowmere still had a watch. Instead I'll go up myself, knee permitting.",
        ],
        topics: &[
            Topic {
                when: When::FirstVisit,
                greetings: &[
                    "Off to the abbey, are you? Then listen to an old soldier.",
                    "Lamplighter. You've the look of someone about to do something brave and stupid. Let me help with the stupid part.",
                ],
                choices: &[choice("I'm listening.", Goto::Node(0)), WORK, choice("Not now, Captain.", Goto::End)],
                nodes: &[
                    Node {
                        text: "Never fight in the open. Back into a corridor and let them come at you one at a time.",
                        choices: &[choice("Anything else?", Goto::Node(1)), choice("Thanks.", Goto::End)],
                    },
                    Node {
                        text: "Drink your potion before you need it, not after. The dead won't wait while you find the cork.",
                        choices: &[],
                    },
                ],
            },
            Topic {
                when: When::Returning,
                greetings: &[
                    "Still breathing. Good. That's the main thing they don't teach you.",
                    "Back from the dark! How's the sword arm?",
                ],
                choices: &[choice("Any more advice?", Goto::Node(0)), WORK, BYE],
                nodes: &[Node {
                    text: "Break their line of sight and most of them lose interest. Rats forget you in a heartbeat. Skeletons take a little longer.",
                    choices: &[],
                }],
            },
            Topic {
                when: When::Deepest(5),
                greetings: &[
                    "Depth {deepest}. In my day we'd have given you a medal. Now all I've got is advice.",
                    "They say you've gone deeper than the old watch ever dared. Proud of you, lamplighter.",
                ],
                choices: &[choice("Let's hear the advice.", Goto::Node(0)), WORK, BYE],
                nodes: &[Node {
                    text: "Down there every one of them hits harder than the last. Steel and mail aren't vanity at that depth. They're your funeral savings.",
                    choices: &[],
                }],
            },
            Topic {
                when: When::Milestone(Milestone::WardenLaidToRest),
                greetings: &[
                    "The Warden's done for? Then the watch salutes you. Both of us.",
                    "Laid the Warden to rest, did you? Knew you had it in you. Mostly.",
                ],
                choices: &[WORK, BYE],
                nodes: &[],
            },
            Topic {
                when: When::Milestone(Milestone::BellRung),
                greetings: &[
                    "Heard that bell from the road. Haven't stood to attention that fast in twenty years.",
                    "That's the sound of a town that isn't finished yet. Well done, lamplighter.",
                ],
                choices: &[WORK, choice("Thanks, Captain.", Goto::End)],
                nodes: &[],
            },
        ],
    },
    Townsperson {
        id: "pell",
        name: "Pell",
        role: "Farmer",
        sprite: ts::VILLAGER,
        portrait: include_bytes!("../assets/portraits/pell.png"),
        wander: 1,
        keeps_fund: false,
        remarks: [
            "Lanterns lit all along the road! The sheep think it's morning. Clover would have loved them, silly creature, she loved anything that glowed.",
            "The well's got a proper winch again, and it only hums a little when you turn it. Is that normal? I don't think that's normal, but it's a lovely rope.",
            "Red cloth flapping in the abbey, right where red cloth should be. I took it for a fox in a coat, at first. This is better, I suppose.",
            "They tell me you fixed the tower stair! I keep the lambs well away from it. Steps are a mystery to a sheep and a danger to everyone else.",
        ],
        topics: &[
            Topic {
                when: When::FirstVisit,
                greetings: &[
                    "Morning! Or evening. Hard to tell since the bells stopped.",
                    "You'll be the lamplighter. My sheep won't go near that abbey. Smart animals, sheep.",
                ],
                choices: &[choice("Seen anything strange?", Goto::Node(0)), choice("Bye, Pell.", Goto::End)],
                nodes: &[Node {
                    text: "Lights moving in the ruin at night. Not lamplight: greener. And the well water tastes of iron.",
                    choices: &[],
                }],
            },
            Topic {
                when: When::Returning,
                greetings: &[
                    "You went down there and came back? I owe Wren a copper.",
                    "Welcome back! Did you see any sheep down there? Asking for a friend.",
                ],
                choices: &[choice("No sheep, sorry.", Goto::Node(0)), choice("Bye, Pell.", Goto::End)],
                nodes: &[Node { text: "Ah well. Shout if you do. Her name's Clover.", choices: &[] }],
            },
            Topic {
                when: When::Deepest(8),
                greetings: &[
                    "Depth {deepest}! I've never even been to the bottom of the well.",
                    "The well's stopped humming since you went that deep. Coincidence? I think not.",
                ],
                choices: &[choice("Bye, Pell.", Goto::End)],
                nodes: &[],
            },
            Topic {
                when: When::Milestone(Milestone::WardenLaidToRest),
                greetings: &[
                    "They say you put the Warden down. I once put down a goose. It's not the same, I know.",
                    "The Warden! Clover would have been proud of you. She was a very proud sheep.",
                ],
                choices: &[choice("Bye, Pell.", Goto::End)],
                nodes: &[],
            },
            Topic {
                when: When::Milestone(Milestone::BellRung),
                greetings: &[
                    "The bell! I dropped my pitchfork when it rang. Still haven't found it.",
                    "My sheep all lay down at once when the bell went. Even the ones I don't have.",
                ],
                choices: &[choice("Bye, Pell.", Goto::End)],
                nodes: &[],
            },
        ],
    },
    Townsperson {
        id: "wren",
        name: "Wren",
        role: "Curious child",
        sprite: ts::CHILD,
        portrait: include_bytes!("../assets/portraits/wren.png"),
        wander: 1,
        keeps_fund: false,
        remarks: [
            "The road glows now, like a path of little orange stars! I counted the lanterns twice. Eight.",
            "I dropped a pebble down the well after they fixed the winch, and it took ages to reach the bottom. Do you think the rats keep their gold down there?",
            "The banners are so red! Nearly better than shiny. I touched one when nobody was looking, and it was soft.",
            "Captain Hask says I can't climb the tower. So I looked at the new steps for a really long time. They're good steps.",
        ],
        topics: &[
            Topic {
                when: When::FirstVisit,
                greetings: &[
                    "Are you going down the dark stairs? Mum says only lamplighters are allowed.",
                    "Is it true you're not scared of anything? Not even skeletons?",
                ],
                choices: &[
                    choice("I'll bring you back something shiny.", Goto::Node(0)),
                    choice("It's too dangerous for you.", Goto::Node(1)),
                ],
                nodes: &[
                    Node {
                        text: "Promise? The rats down there hoard gold, you know. I've seen them carry it!",
                        choices: &[],
                    },
                    Node { text: "That's what grown-ups always say.", choices: &[] },
                ],
            },
            Topic {
                when: When::Returning,
                greetings: &[
                    "You're back! Did you bring me something shiny?",
                    "Did you fight a skeleton? Was it scary? Did it rattle?",
                ],
                choices: &[choice("Not yet.", Goto::Node(0)), choice("They rattle a lot.", Goto::Node(1))],
                nodes: &[
                    Node { text: "Next time, then. You promised. Sort of.", choices: &[] },
                    Node { text: "I knew it! I'm going to tell everyone.", choices: &[] },
                ],
            },
            Topic {
                when: When::Deepest(5),
                greetings: &["Pell says you've been down {deepest} whole floors! Is the bottom made of gold?"],
                choices: &[choice("Not that I've seen.", Goto::Node(0))],
                nodes: &[Node { text: "Keep looking. It's probably at the very bottom.", choices: &[] }],
            },
            Topic {
                when: When::Milestone(Milestone::BellClapperFound),
                greetings: &[
                    "Is that the bell's tongue? It's not shiny. It's better than shiny.",
                    "Can I hold it? I won't drop it. Probably.",
                ],
                choices: &[choice("Just for a moment.", Goto::Node(0)), choice("Not this one, Wren.", Goto::Node(1))],
                nodes: &[
                    Node { text: "It's so heavy! How did you carry it all the way up?", choices: &[] },
                    Node { text: "Then you still owe me something shiny. You promised.", choices: &[] },
                ],
            },
            Topic {
                when: When::Milestone(Milestone::BellRung),
                greetings: &[
                    "You rang the bell! It was so loud. Can you do it again?",
                    "That was better than shiny. That was the best thing that ever happened.",
                ],
                choices: &[choice("Once was enough.", Goto::Node(0))],
                nodes: &[Node { text: "Fine. But I'm telling everyone it was me who sent you.", choices: &[] }],
            },
        ],
    },
    Townsperson {
        id: "bram",
        name: "Bram",
        role: "Keeper of The Hollow Mere",
        sprite: ts::KEEPER,
        portrait: include_bytes!("../assets/portraits/bram.png"),
        wander: 0,
        keeps_fund: false,
        remarks: [
            "The road's lit again, and folk walk home by lantern instead of luck. Two regulars came back this week, and they say the walk makes the drink taste earned. I say the drink manages that by itself.",
            "Well water drawn proper makes a better ale than the pond ever did. Pell says it hums. I say it's the barrels, and I'm not going to argue with them.",
            "From my doorstep I can see red in the abbey again. A town with its banners up is a town that means to stay. I pour a little prouder for it.",
            "Folk are climbing the tower again for the view, and coming down thirsty. I'd have paid for those steps myself, if I'd thought of it.",
        ],
        topics: &[
            Topic {
                when: When::FirstVisit,
                greetings: &[
                    "Mind the step, lamplighter. Sit anywhere you like. There's nobody to stop you.",
                    "A new lamp in the doorway! Welcome to The Hollow Mere. The fire's lit and the barrels are full.",
                ],
                choices: &[
                    choice("What's the news?", Goto::Node(0)),
                    choice("It's quiet in here.", Goto::Node(1)),
                    BYE,
                ],
                nodes: &[
                    Node {
                        text: "Hask holds the corner table most nights, Pell sings to his sheep on the way home, and Mara counts her takings out loud. Hollowmere is smaller than it was, but it's still loud when it wants to be.",
                        choices: &[BYE],
                    },
                    Node {
                        text: "Quiet since the bells stopped. Folk used to come in after the dusk bell, and the walk made the drink taste earned. Now they sit at home with the shutters closed.",
                        choices: &[BYE],
                    },
                ],
            },
            Topic {
                when: When::Returning,
                greetings: &[
                    "Back in one piece, and the first one's on the house. Don't tell Mara.",
                    "There you are. I'd begun setting a place for you by the fire.",
                ],
                choices: &[choice("Heard anything?", Goto::Node(0)), BYE],
                nodes: &[Node {
                    text: "Everything I hear comes up from the cellars by the same road, and it's you. Hask says you fight like a retired watchman. I'm told that's praise.",
                    choices: &[BYE],
                }],
            },
            Topic {
                when: When::Deepest(2),
                greetings: &[
                    "The wardens' halls, is it? Folk go quiet when they say that. I pour a little slower.",
                    "You've the look of someone who's seen the burial halls. Sit by the fire a while.",
                ],
                choices: &[choice("What do the regulars say?", Goto::Node(0)), BYE],
                nodes: &[Node {
                    text: "They talk of the crypts like a bad winter: everyone has an uncle who went in once. Nobody has a story worth buying a drink for. You might.",
                    choices: &[BYE],
                }],
            },
            Topic {
                when: When::Deepest(5),
                greetings: &[
                    "Depth {deepest}. That's deeper than any cellar I ever heard of, and I've heard of a few.",
                    "Down {deepest} floors and back up for a drink. You're the best customer this house has had in years.",
                ],
                choices: &[choice("Any rumours?", Goto::Node(0)), BYE],
                nodes: &[Node {
                    text: "Pell swears the well hums at night and Edric swears it's the bell. I pour what they ask for and keep my own counsel. Mind your footing down there.",
                    choices: &[BYE],
                }],
            },
            Topic {
                when: When::Milestone(Milestone::WardenLaidToRest),
                greetings: &[
                    "The Warden laid to rest, and the corner table hasn't stopped cheering since. I'd tell them to quiet down, but I don't want to.",
                    "They're drinking to you in the corner, lamplighter, and I'm not sure they know your name. Come and have one yourself.",
                ],
                choices: &[BYE],
                nodes: &[],
            },
            Topic {
                when: When::Milestone(Milestone::BellRung),
                greetings: &[
                    "I felt that bell through the floorboards. The whole room stopped, and then everyone started talking at once. Best night The Hollow Mere ever had.",
                    "Every mug on the shelf hummed when the bell rang. I've left them where they are. Seems wrong to touch them.",
                ],
                choices: &[BYE],
                nodes: &[],
            },
        ],
    },
];

// ------------------------------------------------------------- passers-by

/// Folk going about their business, who keep the town moving. They have no
/// conversation: walking into one swaps places with them, with a remark.
pub struct Passerby {
    pub sprite: usize,
    /// Grazes around the pasture rather than walking between errands.
    pub grazes: bool,
    /// Seconds between steps.
    pub pace: f32,
    /// What the log says when the player walks into them; one at random.
    pub remarks: &'static [&'static str],
}

const SHEEP: Passerby = Passerby {
    sprite: ts::SHEEP,
    grazes: true,
    pace: 1.6,
    remarks: &[
        "The sheep bleats and shuffles out of your way.",
        "The sheep gives you a long, suspicious look, then moves.",
        "The sheep steps aside without looking up from the grass.",
    ],
};

/// Who walks the town, in spawn order.
pub const PASSERSBY: [Passerby; 4] = [
    Passerby {
        sprite: ts::WOODCUTTER,
        grazes: false,
        pace: 0.55,
        remarks: &[
            "The woodcutter steps aside. \"Lamplighter.\"",
            "The woodcutter nods. \"Bring the light back up with you.\"",
            "The woodcutter shifts his axe. \"Forest's quiet tonight. Too quiet.\"",
        ],
    },
    Passerby {
        sprite: ts::WASHERWOMAN,
        grazes: false,
        pace: 0.65,
        remarks: &[
            "The washerwoman swings her basket past you. \"Evening, lamplighter.\"",
            "The washerwoman tuts. \"Mind my linen, it's only just dry.\"",
            "The washerwoman squeezes by. \"Can't stop. The well won't draw itself.\"",
        ],
    },
    SHEEP,
    SHEEP,
];

// ------------------------------------------------------------------ the shop

pub const SHOP_NAME: &str = "Hollowmere Provisions";
pub const POTION_PRICE: i32 = 12;
/// Percent Mara takes off everything for the rest of the run once the Warden is laid to rest.
pub const WARDEN_DISCOUNT: i32 = 15;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slot {
    Weapon,
    Armor,
}

pub struct Gear {
    pub name: &'static str,
    pub slot: Slot,
    /// Tiers upgrade in order; each requires the one before.
    pub tier: u8,
    /// Extra damage for weapons, damage reduction for armour.
    pub bonus: i32,
    pub price: i32,
    pub blurb: &'static str,
}

pub const GEAR: [Gear; 10] = [
    Gear { name: "Iron Sword", slot: Slot::Weapon, tier: 1, bonus: 2, price: 30, blurb: "Honest iron. +2 damage." },
    Gear {
        name: "Leather Armor",
        slot: Slot::Armor,
        tier: 1,
        bonus: 1,
        price: 30,
        blurb: "Boiled leather. Blocks 1 damage per hit.",
    },
    Gear {
        name: "Steel Sword",
        slot: Slot::Weapon,
        tier: 2,
        bonus: 4,
        price: 90,
        blurb: "Keen and balanced. +4 damage.",
    },
    Gear {
        name: "Chainmail",
        slot: Slot::Armor,
        tier: 2,
        bonus: 2,
        price: 90,
        blurb: "Riveted rings. Blocks 2 damage per hit.",
    },
    Gear {
        name: "Silvered Sword",
        slot: Slot::Weapon,
        tier: 3,
        bonus: 6,
        price: 200,
        blurb: "Silver-edged steel, bright by torchlight. +6 damage.",
    },
    Gear {
        name: "Warden-forged Plate",
        slot: Slot::Armor,
        tier: 3,
        bonus: 3,
        price: 200,
        blurb: "The grave-wardens' old pattern. Blocks 3 damage per hit.",
    },
    Gear {
        name: "Lampblack Blade",
        slot: Slot::Weapon,
        tier: 4,
        bonus: 8,
        price: 450,
        blurb: "Lamp-smoke black, edge kept amber. +8 damage.",
    },
    Gear {
        name: "Silverweave Hauberk",
        slot: Slot::Armor,
        tier: 4,
        bonus: 4,
        price: 450,
        blurb: "Silver thread through mail. Blocks 4 damage per hit.",
    },
    Gear {
        name: "Dawnsteel Sword",
        slot: Slot::Weapon,
        tier: 5,
        bonus: 10,
        price: 900,
        blurb: "Steel that holds light like a lamp. +10 damage.",
    },
    Gear {
        name: "Dawnplate",
        slot: Slot::Armor,
        tier: 5,
        bonus: 5,
        price: 900,
        blurb: "Plate burnished to a lamp's glow. Blocks 5 per hit.",
    },
];

pub fn gear(slot: Slot, tier: u8) -> Option<&'static Gear> {
    GEAR.iter().find(|g| g.slot == slot && g.tier == tier)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn progress(visits: u32, deepest: i32, milestones: &[Milestone]) -> Progress<'_> {
        Progress { visits, deepest, milestones }
    }

    #[test]
    fn topics_follow_progress() {
        let edric = &ALL[1];
        assert!(matches!(edric.topics[edric.topic_for(&progress(1, 0, &[]))].when, When::FirstVisit));
        assert!(matches!(edric.topics[edric.topic_for(&progress(2, 1, &[]))].when, When::Returning));
        assert!(matches!(edric.topics[edric.topic_for(&progress(3, 2, &[]))].when, When::Deepest(2)));
        let found = [Milestone::BellClapperFound];
        assert!(matches!(edric.topics[edric.topic_for(&progress(3, 2, &found))].when, When::Milestone(_)));
    }

    #[test]
    fn every_townsperson_greets_first_and_returning_visitors() {
        for person in &ALL {
            assert!(matches!(person.topics[0].when, When::FirstVisit), "{}", person.name);
            assert!(person.topics.iter().any(|t| matches!(t.when, When::Returning)), "{}", person.name);
            assert!(person.topics.iter().any(|t| matches!(t.when, When::Deepest(_))), "{}", person.name);
        }
    }

    #[test]
    fn everyone_remarks_on_each_restoration_in_a_line_or_three() {
        for person in &ALL {
            for (info, remark) in restore::ALL.iter().zip(person.remarks) {
                let sentences = remark.matches(['.', '!', '?']).count();
                assert!((1..=3).contains(&sentences), "{} on {}: {sentences} sentences", person.name, info.id);
                assert!(remark.ends_with(['.', '!', '?']), "{} on {} doesn't end", person.name, info.id);
            }
            let unique: std::collections::HashSet<_> = person.remarks.iter().collect();
            assert_eq!(unique.len(), restore::COUNT, "{} repeats a remark", person.name);
        }
    }

    #[test]
    fn talkers_stay_close_to_home() {
        for person in &ALL {
            assert!(person.wander <= 1, "{} wanders off", person.name);
        }
    }

    #[test]
    fn passersby_have_something_to_say() {
        for p in &PASSERSBY {
            assert!(!p.remarks.is_empty() && p.pace > 0.0);
        }
    }

    #[test]
    fn dialogue_links_point_at_real_nodes() {
        for person in &ALL {
            for topic in person.topics {
                assert!(!topic.greetings.is_empty(), "{}", person.name);
                let choices = topic.choices.iter().chain(topic.nodes.iter().flat_map(|n| n.choices));
                for c in choices {
                    if let Goto::Node(i) = c.goto {
                        assert!(i < topic.nodes.len(), "{}: '{}' -> missing node {i}", person.name, c.label);
                    }
                }
            }
        }
    }
}
