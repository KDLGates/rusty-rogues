# Rusty Rogues: World Bible

A short canon reference. **Established** facts appear in the game and must stay
consistent. **Open** threads are hinted at but deliberately unresolved, so new content
may build toward them but shouldn't contradict or prematurely answer them.

## Premise

Beneath the abandoned abbey of **Hollowmere** lies the **Underkeep**: crypts carved by a
forgotten order of grave-wardens and, below them, caverns no map has ever reached. One
winter the abbey's bells stopped ringing. Since then the dead have stirred in their
niches, and older things have crept up out of the deep.

The player is **the lamplighter**, the last one Hollowmere has. They are never named,
never gendered, and never described physically beyond their torch. The torch is the only
light underground, so in this world, light means safety.

Lamplighter is the only calling so far: a generalist, trained to carry light and bring it
back rather than to fight, with no strength sharpened and no weakness laid bare. Other
callings may follow, and the lamplighter is meant to become one specialization among them;
that is not yet decided, so don't write about other callings as canon. The class screen
(`src/class.rs`) holds its description and starting kit.

## Places

- **Hollowmere**: a small, dwindling village in a forest clearing. It has a cobbled
  north road to the abbey, a cross street, a few houses, a well, and a pond. It is lit
  by windows and the few lanterns still burning: the iron lanterns along the north road have
  stood cold since the bells stopped. Townsfolk speak of it fondly but know it is fading. The
  houses keep their doors shut. Only two doors stand open: Mara's shop, Hollowmere Provisions, with
  a sign painted with a potion hanging beside its door, and the tavern, The Hollow Mere, with
  a sign painted with a foaming mug. Pell's sheep graze the meadow by the road in, well away
  from the abbey.
- **Interiors**: every building is furnished plainly, in oak and pine. The shop has shelves of
  bottles and jars along its back wall and a counter with a gap where Mara stands. The tavern
  has a hearth in one corner, two tables with stools, and a long bar across the back, with
  kegs and bottles behind it and a gap where Bram stands. The homes have beds, a hearth, a
  table and stools, and a rug by the door. The bell tower's ground floor holds a few stores.
  In the abbey's nave stand an altar, candles still lit, and rows of pews, some of them
  broken and fallen to rubble. The banners that hung along its north wall came down in that
  winter and are Hollowmere's to rehang (see Restoring Hollowmere).
- **The abbey**: a roofless ruin north of town with crumbling walls and four standing
  pillars in the nave. Its stair down to the Undercroft is the only known entrance, until
  the lamplighter first climbs a rope home.
- **The old well**: a stone well beside the street, full to the brim. Every rope below
  climbs one narrow shaft that comes up in it. The first time the lamplighter climbs home
  the water is thrown out and falls away down the shaft, far out of sight (the winch's
  bucket has a long way to go for it), and from then on the well is the way straight back
  down to the deepest place they have reached.
- **The bell tower**: a small stone tower west of the ruin, still standing. A ladder
  climbs from its ground floor through a trapdoor into the belfry, where the great bell
  hangs from a beam with its rope below it. Without its clapper the bell's mouth is empty.
  From up there the whole village can be seen below, ringed by the forest.
- **The Underkeep** is worked stone above and natural rock below: a run of crypt levels,
  then caverns all the way down. Each stretch is darker and less welcoming than the last.
  The wardens' records "end where the stonework does". By depth:
  - **The Undercroft** (1): the abbey's cellars. Broad halls of warm sandstone held up by
    rows of pillars; the last place below that feels built for the living. Worn red runners
    still lie down some halls.
    The stair comes down into the abbey's stores: barrels, crates and racks of bottles along the
    walls, candles still burning, a cold brazier waiting by the ladder. Somewhere off the way
    down lies a larder the rats have got into; whatever they have left of the stores is still
    worth the fight.
  - **The Crypt** (2 and 3): the wardens' burial halls. Dressed stone, flagstone floors and
    brick walls, rooms joined by corridors, some mossy, some flooded. Burial niches are cut
    into the walls and stray bones lie on the floor. Some halls are laid with rows of grave
    slabs.
  - **The Ossuary** (4 and 5): the last of the stonework. Cramped rooms heaped with bones,
    joined by long crooked passages, niches everywhere, and shelves of skulls cut into the
    walls. Nothing grows. It is the deepest the wardens built. (Open: whether this is where "the Warden keeps the door".)
  - Some crypt rooms are shut behind heavy doors, left from when the wardens kept their
    dead in. A door blocks the way and the view until it is pushed open, which takes a
    moment. Nothing but the lamplighter and the creatures hunting them will open one, bar the
    patrols (see Creatures). The caves have none.
  - On every crypt level some rooms are kept as shrines, candles still burning in their
    corners under banners worked with the abbey's bell; others lie forgotten under cobwebs
    and stone fallen from the vault.
  - **The Caverns** (6): the first natural rock, below the last crypt. Dirt floors, moss,
    shallow pools and pale mushrooms.
  - **The Drowned Caves** (7): caves half under black, cold water.
  - **The Black Hollows** (8 and every depth below): vast open dark of red-black
    rock where only pale fungus grows. Embers drift up out of cracks in the floor from
    somewhere deeper still. No map reaches this far. (Open: what burns below.)
- **Cracked walls**: now and then a stretch of crypt wall, from the Undercroft to the
  Ossuary, is cracked through. Struck three times it crumbles, opening on a small hollow
  behind it that holds old gold and, sometimes, a curio. Nobody says who left them there. Others close off a short
  way to another part of the floor, and a creature thrown hard against any of them goes through it.
- **The wardens' last round**: the order walked the crypts every dusk with a lamp, and each floor had its duty: light the braziers, see that every one of the dead lies in his niche, work the sluices, keep the keys. Nobody has walked it since the bells stopped.
- **The ropes**: every landing below has a ladder up to the landing above, and beside it a
  rope that climbs straight back to town, up the shaft of the old well. Nobody has explained who keeps them hung. (Open.)

## History

- The **Order of grave-wardens** built the crypt and tended its dead. Their prayers kept
  the dead quiet.
- The abbey bells rang **every dusk for three hundred years**.
- One winter the bells **stopped**. The wardens' prayers fell silent with them, and the
  dead began to walk.
- Brother Edric is the last of the abbey. The order's records say only that **"the Warden
  keeps the door"**, which suggests something was sealed away below.

## People of Hollowmere

| Name | Role | Voice and notes |
| --- | --- | --- |
| Mara | Provisioner, runs Hollowmere Provisions | Brisk, practical, warm under a mercantile shell; jokes about prices. Sells potions and tiered weapons and armor. |
| Brother Edric | Last monk of the abbey | Grave, formal, kind. The lore-keeper: speaks of bells, wardens, records. Keeps a book of what the lamplighter learns below (see Edric's records) and the fund for restoring Hollowmere. |
| Captain Hask | Retired watch captain | Gruff and fatherly; gives tactical advice in soldier's idiom. Posts one bounty at a time for the next trip below (clear a closet, light a level's braziers, or go down and back without a potion; mending the lanterns and the tower stair adds two more trips) and pays in gold on the lamplighter's return, with a curio from the old watch's stores for the hard ones. |
| Pell | Farmer | Rambling and comic, but notices real omens (green lights, the well humming, iron-tasting water). Lost a sheep named Clover. |
| Wren | Village child | Eager and fearless. Wants "something shiny"; believes rats hoard gold. |
| Bram | Keeper of The Hollow Mere | Genial and unhurried; a good listener who hears every rumour in the village and keeps his own counsel. Stays behind his bar. Humour is dry and warm. |

Besides these six, a few unnamed villagers go about their errands: a woodcutter and a
washerwoman walk the streets, and pass a remark when the lamplighter gets in their way. They
have no conversations of their own. The six above keep to their usual spots, so they can
always be found.

Dialogue changes with progress: **first visit** (welcome), **returning** (after going
below), **deepest depth reached** (2, 5, 8 so far), then **story milestones**.
Besides that, the town remarks on the lamplighter's last trip (nearly died, lit a floor's braziers, fled the Warden,
killed a great many goblins, walked into an ambush, and so on, or two such things at once), on what was just bought,
mended or rung in town, and on what a run of trips has made them known for: bringing light, boldness, care, or recklessness.
These remarks speak only of what the lamplighter did.

## Creatures

| Creature | Notes |
| --- | --- |
| Rat | Fast and weak. Wren claims they hoard gold, and they do drop it. |
| Slime | Slow and tough; green ichor. |
| Goblin | Appears from depth 2. Older things "crept up out of the deep". |
| Skeleton | Appears from depth 3. The wardens' risen charges. Hits hard. |
| Gloamwing | Appears from depth 6. A big, pale cave bat from below the stonework. Bites and darts back out of reach, so it must be struck as it comes in. |
| Cragback | Appears from depth 8. A slow, hulking crawler of the deep caverns whose stony shell turns 2 damage from every blow. Hits very hard. |
| Eel | Appears in lakes from depth 6: nearly every lake in the caverns (6 to 8) holds one, and below that about one lake in five. A long, dark-backed eel with a pale belly and a flicker of blue light along it, never found out of the water. It patrols submerged and unseen, stalks anyone at the water's edge, and bursts out when they wade in or come close. It bites at the water's edge. Every few seconds it gathers a charge in the water, lighting it for about a second: the whole of a small lake, or the stretch around the eel in a big one, then jolts whoever is still wading in it, a harder blow than a bite that staggers them. Dry ground is never shocked, and a shock that finds no one leaves the eel stunned and open. If the lamplighter slips away it sinks back under and patrols again. |
| The Warden | Stands beside the stair down at depth 5, the last of the crypts, in the Warden's hall: the one wide, open room in the Ossuary, held up by four pillars, where a few of the dead keep watch with it. It looks like a jailer gone bad: a hulking figure in a brimmed iron helm with pale eyes in its shadow, a sickly grey scowl, rust-eaten pauldrons over mail, a faded red tabard, a ring of keys at its belt, and a length of chain ending in a shackle. It swings the chain overhead and casts it down a straight line; whoever is still on that line when it lands is struck and dragged to the Warden's feet, while a cast that misses leaves it hauling the chain back, open to blows. Walls stop the chain, but not the pillars of its own hall: the chain goes through one and drags it down on the Warden, and a cast that brought stone down and caught no one leaves it reeling under it. Until the last pillar falls its mail turns most of a blow. If nobody draws it into pulling one down, it loses patience and does so itself. Up close it heaves the chain back and sweeps it low across the ground before it and to either side, a heavier blow than any other that throws the lamplighter back a pace; only stepping clear of the sweep avoids it, and a sweep that finds no one leaves it open. It holds its post until roused, then never loses the trail, though if the lamplighter leaves its floor it returns to its post, its wounds closed. While it stands, it will not let the lamplighter take the stair. Beaten down on its feet before its own pillars have done much of the work, it goes berserk first and tears the hall down around the lamplighter. Struck down, it reels and topples, and as it hits the floor the clapper of the great bell falls from its robes and goes down the stair, iron on stone, further and further away; the body crumbles to dust while a pale shade rises from it and fades. Laid to rest, it does not rise again. (Open: what it was, why it held the clapper, and what lies beyond the door it kept.) |

Creatures keep haunts, and furnish them to suit. Rats make nests of straw and rags and
drag burst grain sacks against the wall; slimes pool in puddles of ooze beside cracked
urns; goblins hoard what they scavenge in chests, heaps of coin and gilt cups; the
risen dead lie among headstones, grave slabs and heaps of bones; gloamwings roost among
stalagmites; cragbacks den among boulders. A haunt only leans one way: its own kind is
likelier there than elsewhere, and other creatures wander in all the same.

Monsters grow tougher with depth, and some always keep watch near the stairs down. About
one in five of the rest are **patrollers**: they walk a round of the level's halls, stopping
at each place a while, instead of wandering, and they open doors in their way and pull them
shut behind them a moment later. A patroller that sees a door the lamplighter has opened and
left standing open knows someone has passed, and goes looking; a door that was already open
when the lamplighter arrived means nothing to it. Like the rest, a patroller that sees the
lamplighter is roused for good. Now and
then a pack of one kind lies in wait in a small dead-end chamber, sitting on a little gold,
and does not stir until it sees the lamplighter in the doorway. They notice the lamplighter by sight and lose the trail
a few seconds after line of sight breaks. Unless two packs have fallen out (see The nights), they never fight each other. Every creature draws
back before it strikes, so a quick step aside makes it miss and leaves it open, and a blow
then (or a lucky heavy one) drives it back a pace. The Warden alone gives no ground.

## The nights

No two nights below are alike. Some packs keep to a purpose of their own, and which purposes are
common makes each night (each run) what it is: the Restless Night, the Quarrelling Night, the Hunting
Night, the Still Night, the Telltale Night, the False Calm, the Long Truce. Four are known:

- **Quarrels**: two packs of different kinds have met and mean to settle it. They look to each
  other first, and to the lamplighter only when the lamplighter is the nearer.
- **Lookouts**: one of a pack watches, and on seeing the lamplighter throws back its head to call
  the rest of it from elsewhere. A blow or the lamp's flare in time stops the call.
- **Runners**: when a pack is bloodied, one that hangs back may run to fetch whoever is nearest.
- **Sleepers**: a pack asleep around a little gold. The lamp's light doesn't wake it; a blow, a
  flare, a call or a step too close does.

## Phenomena

- **The silence of the bells**: the root of the curse. The great bell's clapper was below,
  with the Warden. Brought back and hung, it lets the lamplighter ring the bell again, once,
  for the first time since that winter; afterwards Edric rings it every dusk, as the wardens
  did. The clapper is too heavy for the ropes, so it goes the only way left: down to depth 7, where the old well's shaft comes down over black water. There the lamplighter hitches it to a rope let down from above and holds the spot while the town hauls it up. The rope at depth 6 climbs to town by the same shaft. After depth 7, with the town's help, the lamplighter hangs it and rings the bell, and from the belfry a single far light shows beyond the forest. (Open: why the bells stopped, how the clapper came to be below, and what the ringing
  means for the dead.)
- **Green lights** moving in the abbey ruin at night, "not lamplight". (Open.)
- **The humming well** and its iron-tasting water since the bells stopped. Pell reports
  that the humming fades as the lamplighter goes deeper. (Open.)
- **Shallow water** below slows anyone who wades through it, monster or lamplighter, except the eels that live in it.

## Items and economy

- **Gold** is found below and spent in town, on Mara's wares or given to Brother Edric for
  Hollowmere's restoration (below). The lamplighter starts with 35.
- **Curios** are small trinkets found in monster closets and behind cracked walls, never
  sold. Each bends one rule for whoever carries it, and the lamplighter can carry three: finding
  a fourth means leaving one behind. Established so far: the **rat-bone charm** (rats keep
  their distance, unless cornered), the **Warden's ring of keys** (closet packs are slow to
  stir at the sight of the lamplighter), **Clover's collar** (monsters notice the lamplighter only
  from nearer), and **Pell's lucky fleece** (once on each level, a killing blow leaves the
  lamplighter at 1 HP), and **wick-ash** (the lamp flare heals the lamplighter a little for each foe it drives back); mending Hollowmere adds two more (see Restoring Hollowmere). The collar and the fleece are named for Pell's flock; how they came
  below is not said. The collar is worn leather with a tag and no bell.
- **Cursed curios** are the few that give strength at a cost, and will not be put down once taken
  up: the **headsman's whetstone** (blows given are half again as heavy, blows taken a quarter),
  **grave-tallow** (each kill heals a little, and potions heal half as much) and the **cracked
  lens** (the flare recovers twice as fast, but the light draws every eye it reaches). Who cursed them is
  not said, and Hask never pays in them.
- **The bell clapper** is carried, not sold or used. It is the one item that matters to the
  story.
- **Healing potions** restore 40% of health, at most 32 points, and take a second to drink, during which you are helpless. A second cannot be drunk for eight seconds after the first.
- **Gear tiers** must be bought in order: Iron Sword (+2 damage), Steel Sword (+4), then
  Silvered Sword (+6); Leather Armor (blocks 1), Chainmail (blocks 2), then Warden-forged
  Plate (blocks 3), made to the grave-wardens' old pattern. Two more tiers follow for
  gold that has nothing else to buy: Lampblack Blade (+8) and Silverweave Hauberk (blocks 4),
  then Dawnsteel Sword (+10) and Dawnplate (blocks 5); both pairs are named for lamp-smoke,
  silver and first light, and say nothing about who made them. The starting kit is a
  "lamp-hook" and "work clothes". Further tiers should continue the material ladder and fit
  the setting.

## Restoring Hollowmere

Four pieces of the village fell to ruin when the bells stopped. Brother Edric keeps the
fund the lamplighter's gold goes into, and anyone in the village will say what they make of
the work once a piece is done:

| Piece | What it looks like | Cost | What it opens |
| --- | --- | --- | --- |
| The north-road lanterns | Eight iron lanterns stand cold along the road to the abbey; relit, they burn and pool light on the grass. | 60 | Hask posts scouting trips |
| The well's winch | A snapped frame and a frayed rope; mended, a frame, crank and bucket. | 100 | The well-bucket curio |
| The abbey's banners | The nave's north wall is bare; rehung, red banners hang along it. | 160 | The nave ribbon curio |
| The bell tower's stair | Fallen planks and rubble choke the tower's foot; cleared, new timber steps stand by the ladder. | 220 | Hask posts unhurt trips |

Gold is given a little at a time and what is given is kept: it outlives the lamplighter,
so a death never undoes the work. Restoring Hollowmere is variety, never power: each piece
opens a new find (a curio or a bounty) for later runs and gives the villagers new things
to say. The finds are other ways to play, not stronger ones: the **well-bucket** (a stave
bucket on a rope, for potions that drink twice as fast and heal a quarter less), the **nave
ribbon** (red cloth from the abbey, so patrollers never grow wary of doors the lamplighter
leaves open), Hask's **scouting trip** (down to a new depth and back, to tell him what the
lanterns' light showed of it) and his **unhurt trip** (the same, without taking a blow). A daily descent
leaves the town's curios out, so everyone's dungeon holds the same finds. The bell tower's ladder to the
belfry works throughout, so the great bell can always be rung.

## Edric's records

Edric keeps a book of what the lamplighter learns below, in his own hand and kept from run to
run (the **records**, on the menu). It has two parts:

- **The bestiary**: a creature's first slaying earns it an entry in Edric's voice; ten kills
  add its numbers; a hundred add a further line. For creatures the wardens knew (rat, slime,
  skeleton) the line is from "the wardens' notes", written in their record-keeping voice. For
  creatures from below the stonework (goblin, gloamwing, cragback) the wardens left nothing,
  since their records end where the stonework does, so the line is Edric's own, in the margin.
  The Warden has an entry only for being laid to rest.
- **Torn pages**: scraps of the wardens' records, one to two sentences each, found lying in
  the middle of some shrines on the crypt levels (depths 1 to 5) and copied into the book.
  They are everyday record-keeping (candles, oil, keys, the dusk count, sealing a niche) and
  speak of the order's work at its best, while the bells still rang. A page may only lean on an
  Open thread (the door, the green lights, the humming well, the ropes, what burns below) once
  the lore's owner has approved it; none does yet.

## Story milestones

- **The Warden laid to rest**: the guardian of whatever the order sealed away, met at
  depth 5. Mara, Hask and Pell celebrate.
- **Bell clapper found**: the clapper of the great bell, a heavy iron weight the Warden
  drops. Edric asks for it to be brought to the tower; Wren thinks it's better than shiny.
- **The bell rung**: the lamplighter hangs the clapper and rings the great bell in the
  tower. It is the run's ending beat: the whole town hears it and everyone reacts, but the
  Underkeep is still below and the run goes on. Once the bell has rung, the lamplighter may
  swear **vows** before a descent: self-imposed hardships in the abbey's monastic manner
  (*Dry Flask*: no potions from Mara; *Waking Chain*: the Warden roused the moment the
  lamplighter reaches its floor). A vow is a choice, never a reward, and each is recorded
  against the run it was sworn for.

## Tone and style

- **Mood**: melancholy folk-horror with warmth. The dark is dangerous and the town is
  worth protecting. Humor is gentle and comes from the townsfolk, never from the dead.
- **Prose**: plain, concrete, short sentences. No modern idiom or technology, and no
  real-world religions by name (the abbey's faith stays unnamed).
- **Names**: English-rural and monastic (Hollowmere, Edric, Pell, Wren, Clover). Places
  are compound English words (Underkeep, Hollowmere).
- **Dialogue**: one to three sentences per line. Each topic needs at least two alternative
  greetings. Reply labels are short first-person phrases. `{deepest}` is substituted with
  the deepest depth reached.
- **Level signs**: a capitalised title plus short hint lines of about 30 characters each.
- **The player** is addressed as "lamplighter", never by name or gender.
- **Sound**: grounded, earthy and slightly muffled, as if heard by torchlight. No bells or
  chimes anywhere, since the bells' silence is canon, except the one toll of the great
  bell when the lamplighter rings it. No melody in ambience, no
  intelligible words, and gender-neutral player vocals. See [audio.md](audio.md).
