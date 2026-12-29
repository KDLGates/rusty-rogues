"""The soundtrack of Rusty Rogues, as written. All of it is original to this game (see LICENSE).

One tune runs through everything: the fifth, the root, the second, the third (A D E F in the town's key), which
then steps back to the second and stops. The great bell of Hollowmere has no clapper, and the tune has no last
note. It is given one in two places: in the town once the bell hangs again, and when the lamplighter dies.

A `Section` is a few bars that can follow any other of its set. Its stems start together and are faded in and out
by the game: `core` always sounds and must stand alone; `voice` is a line over it; `tread` is danger nearby; `bell`
is the missing note; `brass` is the weight of a harder fight.
"""

from engine import BREATH, PUSH, SWELL, Clock, midi, parse

NEAR, HALL, FAR = (1.3, 0.30, 3000), (2.2, 0.5, 2800), (4.2, 0.95, 2600)
SPACES = {"near": NEAR, "hall": HALL, "far": FAR, "drums": (2.2, 0.35, 1800)}
SECTIONS = []


class Section:
    def __init__(self, set_, name, beats, tempo, stems, tail=3.0, spaces=SPACES):
        self.set, self.name, self.beats, self.tail, self.spaces = set_, name, beats, tail, spaces
        self.bar = {"town": 3, "bones": 5}.get(set_, 4)
        self.clock = Clock(tempo if isinstance(tempo, list) else [(0, tempo), (beats, tempo)], beats)
        self.stems = stems
        SECTIONS.append(self)


def low(s, name, text, vel, **k):
    """Long low notes that swell and leave a breath after."""
    s.line(name, text, vel, **{"attack": 0.5, "release": 1.1, "over": 0.5, "shape": SWELL, "space": "hall", "bright": 1700, **k})


def tread(bar, note, bars):
    """Something is near: a soft step, and a lean toward the next one."""

    def play(s):
        for b in range(bars):
            s.hit("thud", [(b * bar, 0.8), (b * bar + bar / 2 + 0.5, 0.45)], 0.55, space="drums", bright=320)
            s.strike("spic", f"{note}:.5", 0.30, start=b * bar + bar - 0.5, bright=1500, ring=0.5, space="hall")
            if b % 2:
                s.line("basses", f"{note}:{bar - 0.2}*.22", 0.2, start=b * bar, attack=0.8, release=0.8, bright=700)

    return play


# ---- Hollowmere: D minor, three in a bar, one guitarist ---------------------------------------------------------

TOWN = [(0, 60), (4, 64), (14, 66), (19, 60), (21.5, 50), (23.9, 46)]
PICK = {
    "a": [(0, "b"), (1, 0), (1.5, 1), (2.5, 2)],
    "b": [(0, "b"), (0.5, 0), (1, 1), (2, 0)],
    "c": [(0, "b"), (1, "*")],
    "d": [(0, "b"), (1, 0), (2, 1), (2.5, 0)],
    "e": [(0, "b"), (1.5, "*")],
    "q": [(0, "b"), (0.5, 0), (1, 1), (1.5, 2), (2, 1), (2.5, 0)],
    "r": [(0, "b"), (0.5, 1), (1, 2), (1.5, 3), (2, 2), (2.5, 1)],
    "s": [(0, "b"), (0.5, 0), (1, 2), (1.5, 1), (2, 3)],
    "z": [(0, "b"), (1, 0)],
}


def guitar(bars, tune, vel):
    """Bass, inner voices and tune under one pair of hands. A bar is `bass, inner voices, picking`."""

    def play(s):
        from engine import note

        def pluck(b, p, v, end, late=0.0):
            t = s.clock(b) + s.rng.normal(0, 0.009) + late
            x = note("guitar", p, end - s.clock(b), v, s.rng, release=0.5, bright=1500 + 3200 * v)
            s.put(x, t, 1.25, (p - 60) / 160)

        for i, (bass, inner, pick) in enumerate(bars):
            start, inner = i * 3, [midi(n) for n in inner.split()]
            end, soft = s.clock(start + 3) + 0.1, 0.85 if i in (6, 7) else 1
            for b, k in PICK[pick]:
                if k == "b":
                    pluck(start, midi(bass), 0.62 * soft, end)
                elif k == "*":
                    for j, p in enumerate(inner):
                        pluck(start + b, p, 0.36 * soft, end, 0.022 * j)
                elif k < len(inner):
                    pluck(start + b, inner[k], (0.41 if b % 1 == 0 else 0.36) * soft * s.rng.uniform(0.88, 1.08), end)
        for b, p, d, _ in parse(tune)[0]:
            lean = 1.08 if b % 3 == 0 else 0.95 if b % 1 == 0 else 0.82
            pluck(b, p, vel * lean * (1 + 0.012 * (p - 70)), s.clock(b + d) + 0.25, 0.012)

    return play


def last_note(s):
    s.strike("guitar", "D5:3*.7", 0.7, start=21, ring=3)
    s.strike("harp", "D3+A3:3*.35", 0.35, start=21, ring=3, space="hall")
    s.strike("glockenspiel", "D6:3*.05", 0.05, start=21, ring=3, space="far", bright=3500)


Section("town", "a", 24, TOWN, {
    "core": guitar([("D2", "A3 D4 F4", "a"), ("C3", "A3 C4", "b"), ("Bb2", "F3 A3 D4", "d"), ("G2", "D3 Bb3 D4", "c"),
                    ("F2", "A3 D4", "b"), ("G2", "Bb3 D4", "d"), ("A2", "A3 D4 E4", "a"), ("D2", "A2", "z")],
                   "A4:1.5 D5:.5 E5:1 | F5:2 E5:1 | D5:1.5 C5:.5 A4:1 | Bb4:2 r:1 | A4:1.5 D5:.5 E5:1 | G5:1.5 F5:.5 D5:1 | E5:3 | r:3", .72),
    "voice": lambda s: low(s, "violas", "F3:3 | E3:3 | D3:6 | F3:3 | D3:3 | E3:5", .20, pan=.3, bright=1900),
    "bell": last_note,
})
Section("town", "b", 24, TOWN, {
    "core": guitar([("D2", "A3 D4 F4", "q"), ("C3", "A3 C4 F4", "c"), ("Bb2", "F3 Bb3 D4", "a"), ("G2", "D3 G3 Bb3", "b"),
                    ("F2", "A3 D4 F4", "e"), ("E2", "G3 Bb3 D4", "d"), ("A2", "A3 C#4 G4", "a"), ("D2", "A2", "z")],
                   "A4:1 D5:.5 E5:.5 F5:1 | A5:2 G5:1 | F5:1.5 E5:.5 D5:1 | C5:1 D5:1 Bb4:1 | A4:1.5 D5:.5 F5:1 | E5:1 D5:1 G4:1 | E5:1 C#5:2 | r:3", .76),
    "voice": lambda s: low(s, "clarinet", "r:3 | r:1 C4:2 | D4:3 | r:1 Bb3:2 | A3:3 | G3:3 | A3:4", .22, pan=-.3, attack=.2, bright=2200),
    "bell": last_note,
})
Section("town", "c", 24, TOWN, {
    "core": guitar([("F2", "C3 A3 C4 F4", "r"), ("E2", "C3 G3 C4 E4", "r"), ("D2", "A2 F3 A3 D4", "s"), ("A2", "E3 A3 C4 E4", "r"),
                    ("Bb2", "F3 Bb3 D4 F4", "r"), ("A2", "F3 A3 C4 F4", "s"), ("G2", "D3 G3 Bb3 D4", "r"), ("A2", "E3 A3 C#4 G4", "s")], "", .7),
    "voice": lambda s: s.line("cello", "A3:1.5 C4:.5 F4:1 | E4:2 D4:1 | D4:1.5 E4:.5 F4:1 | E4:1 C4:2 | D4:1.5 C4:.5 Bb3:1 | A3:2 C4:1 | Bb3:1 D4:1 G3:1 | A3:3",
                              .50, pan=-.25, layer=1, bright=3300, late=-.04, space="hall"),
})


def town_d(s):
    s.line("cello", "F3:3 | A3:3 | F3:3 | G3:2 D3:1 | F3:3 | Bb3:2 G3:1 | D3:1 C#3:2 | D3:3", .34, pan=-.25, layer=1, bright=2600, attack=.25, release=.6, space="hall")
    s.line("violin", "A4:6 | Bb4:6 | A4:3 | Bb4:3 | A4:5.6", .15, pan=.35, layer=1, bright=2600, attack=.9, release=1.2, over=.4, space="hall")


Section("town", "d", 24, TOWN, {
    "core": guitar([("D2", "A3 D4 F4", "a"), ("C3", "A3 C4 F4", "d"), ("Bb2", "F3 A3 D4", "a"), ("G2", "D3 Bb3", "b"),
                    ("F2", "A3 D4", "d"), ("G2", "Bb3 D4 F4", "c"), ("A2", "A3 D4 E4", "a"), ("D2", "A2", "z")],
                   "A4:1.5 D5:.5 E5:1 | F5:2 E5:1 | D5:1.5 C5:.5 A4:1 | Bb4:1 A4:.5 Bb4:.5 D5:1 | A4:1.5 D5:.5 E5:1 | G5:1.5 F5:.5 D5:1 | E5:3 | r:3", .68),
    "voice": town_d,
    "bell": last_note,
})

# ---- The cellars: the town's tune heard through the floor -------------------------------------------------------

SLOWING = [(0, 58), (16, 60), (22, 54), (23.9, 50)]


def cellar_a(s):
    s.strike("celliPizz", "D2:2 A2:1 D3:1 | D2:2 Bb2:1 G2:1 | Bb2:3 F2:1 | G2:2 D3:2 | A2:3 E2:1 | A2:4", .55, pan=-.1, bright=1800)
    s.strike("harp", "r:1 F3+A3:3 | r:1 G3+Bb3:3 | r:1 D3+F3:2 A3:1 | r:1 Bb3+E4:3 | r:1 D4:1 E4:2 | r:2 C#4:2", .30, pan=.25, space="hall", bright=2300)
    low(s, "basses", "D2:7.5 r:.5 | Bb1:4 | G1:4 | A1:7.5", .26, bright=900)


def cellar_b(s):
    s.strike("celliPizz", "F2:2 C3:1 F3:1 | E2:2 C3:1 G2:1 | D2:2 A2:1 F2:1 | Bb2:3 A2:1 | G2:2 Bb2:1 D3:1 | A2:2 E2:2", .55, pan=-.1, bright=1800)
    s.strike("harp", "r:1 A3+C4:2 F4:1 | r:1 G3+C4:2 E4:1 | r:1 F3+A3:2 D4:1 | r:1 F3+D4:3 | r:1 Bb3+D4:2 G4:1 | r:1 E4:1 C#4:2", .30, pan=.25, space="hall", bright=2300)
    low(s, "basses", "F1:4 | E1:4 | D2:4 | Bb1:4 | G1:4 | A1:3.6", .24, bright=900)


def cellar_c(s):
    s.strike("guitar", "A3:1.5 D4:.5 E4:2 | r:4 | F4:1 E4:1 D4:2 | r:4 | A3:1 D4:1 E4:2 | r:4", .55, pan=-.2, ring=2.6, bright=2600)
    low(s, "basses", "D2:11 r:1 | D2:11", .26, bright=800)
    s.strike("celliPizz", "D2:4 | r:3 A2:1 | D2:4 | r:3 A2:1 | D2:4 | A2:4", .42, bright=1500)


Section("cellars", "a", 24, SLOWING, {
    "core": cellar_a,
    "voice": lambda s: s.line("bassoon", "A3:1.5 D4:.5 E4:2 | D4:1 Bb3:2 r:1 | F4:1.5 E4:.5 D4:2 | E4:1 D4:1 Bb3:2 | A3:2 D4:1 E4:1 | E4:3 r:1", .34, pan=.1, bright=2300, space="hall"),
    "tread": tread(4, "D2", 6),
})
Section("cellars", "b", 24, SLOWING, {
    "core": cellar_b,
    "voice": lambda s: s.line("violas", "C4:3 F4:1 | E4:2 C4:2 | D4:2 F4:1 E4:1 | D4:3 F4:1 | G4:2 D4:1 Bb3:1 | A3:3 r:1", .34, pan=-.2, bright=2400, space="hall", attack=.15),
    "tread": tread(4, "D2", 6),
})
Section("cellars", "c", 24, SLOWING, {
    "core": cellar_c,
    "voice": lambda s: s.line("clarinet", "r:4 | r:1 D4:1 C4:.5 A3:1.5 | r:4 | r:1 Bb3:1 A3:.5 F3:1.5 | r:4 | r:1 G3:1 A3:2", .32, pan=.35, bright=2000, space="far"),
    "tread": tread(4, "D2", 6),
})

# ---- The burial halls: D with a flat second ---------------------------------------------------------------------

STONE = [(0, 54), (10, 52), (19, 48), (20, 46)]
HALLS = {**SPACES, "hall": (3.2, .55, 2400)}


def piano(s, notes, dark=1300, vel=.5):
    s.strike("piano", notes, vel, ring=7, bright=dark, pan=-.1, space="far", loose=.02)


def halls_a(s):
    low(s, "cello", "D2:8 | C2:4 D2:4 | D2:3.5", .42, layer=1, pan=-.15, bright=1600)
    s.line("cello", "r:8 | A2:3 D3:1 | E3:4 | F3:2 E3:1.7", .46, pan=.2, layer=1, attack=.2, release=.9, bright=2300, over=.15, space="hall")
    piano(s, "D1:6.5 A5:.5*.12 Bb5:3*.09")


def halls_b(s):
    low(s, "cello", "D2:7.5 r:.5 | Bb2:4 | A2:7", .42, layer=1, pan=-.15, bright=1600)
    s.line("cello", "F3:3 E3:1 | D3:2 A2:2 | D3:4 | E3:5", .44, pan=.2, layer=1, attack=.2, release=.9, bright=2200, over=.15, space="hall")
    piano(s, "D1:5.5 F5:.75*.12 E5:1.75*.09 Bb1:4*.45 A1:4*.4")


def halls_c(s):
    low(s, "cello", "D2:7.5 r:.5 | Eb2:4 | D2:7", .42, layer=1, pan=-.15, bright=1600)
    s.line("cello", "r:2 A2:1 D3:1 | Eb3:4 | G3:3 F3:1 | Eb3:2 D3:2 | D3:3", .46, pan=.2, layer=1, attack=.2, release=.9, bright=2300, over=.15, space="hall")
    piano(s, "D1:8 Eb1:4*.45 D1:5*.4")


def chorale(s):
    for part in ("A3:4 | Bb3:8 | A3:7", "F3:4 | G3:8 | F3:4 | F#3:3"):
        s.line("trombone", part, .26, pan=.25, layer=1, attack=.4, release=1.2, bright=1100, space="far", shape=SWELL)


Section("halls", "a", 20, STONE, {
    "core": halls_a,
    "voice": lambda s: s.line("violin", "r:6 A4:8 r:1 Bb4:4", .12, pan=.35, layer=1, attack=1.6, release=2, bright=2400, over=.8, shape=SWELL, space="far"),
    "tread": tread(4, "D2", 5),
}, 4, HALLS)
Section("halls", "b", 20, STONE, {
    "core": halls_b,
    "voice": lambda s: s.line("horn", "r:4 | r:2 A3:1 D4:1 | F4:2 D4:2 | E4:5", .26, pan=.3, layer=1, attack=.2, release=1.1, bright=1400, space="far"),
    "tread": tread(4, "D2", 5),
}, 4, HALLS)
Section("halls", "c", 20, STONE, {"core": halls_c, "voice": chorale, "tread": tread(4, "D2", 5)}, 4, HALLS)

# ---- The bone rooms: five in a bar, the tune with its second and fifth bent flat ----------------------------------

DRY = {**SPACES, "near": (.9, .32, 3200), "hall": (1.8, .45, 2600)}


def bones_a(s):
    s.strike("marimba", "D3:1.5 Ab3:1 D3:1 F3:1.5 | D3:1.5 Ab3:1 r:2.5 | D3:1.5 Ab3:1 D3:1 Eb3:1.5 | C3:1.5 G3:1 r:2.5", .55, pan=-.2, bright=2400)
    s.strike("woodblock", "r:7.5 C4:.25*.10 C4:.5*.07 r:9.5 C4:.33*.08 C4:.33*.06 C4:.5*.05", .1, pan=.5, bright=3000, space="hall")
    low(s, "basses", "D2:9.5 r:.5 | D2:9", .26, bright=900)


def bones_b(s):
    s.strike("celliPizz", "D2:2.5 Ab2:2.5 | Bb2:2.5 F2:2.5 | G2:2.5 Db3:2.5 | C3:5", .55, pan=-.1, bright=1800)
    s.strike("marimba", "r:1.5 F4:1 D4:2.5 | r:1.5 Bb3:1 D4:2.5 | r:1.5 Bb3:1 E4:2.5 | r:1.5 G3:1 Eb4:2.5", .36, pan=.25, bright=2400)
    low(s, "basses", "D2:5 | Bb1:5 | G1:5 | C2:4.5", .25, bright=900)


def bones_c(s):
    piano(s, "D1:10*.5 Eb1:10*.45")
    s.strike("marimba", "r:3 Ab4:.25*.2 Ab4:.25*.16 Ab4:1.5*.22 | r:5 | r:2 Eb5:.33*.14 Eb5:.33*.12 Eb5:2.34*.17", .2, pan=.4, bright=2600, space="hall")
    low(s, "violas", "r:5 D3+Eb3:4.5 r:5.5 | C3+Db3:4", .22, pan=-.3, bright=1500)
    low(s, "basses", "D2:9 r:1 | Eb2:9", .22, bright=800)


Section("bones", "a", 20, 66, {
    "core": bones_a,
    "voice": lambda s: s.line("oboe", "r:5 | r:1 Ab4:2 G4:1 F4:1 | r:5 | r:1 Eb4:2.5 D4:1", .22, pan=.2, bright=2300, space="hall"),
    "tread": tread(5, "D2", 4),
}, 3, DRY)
Section("bones", "b", 20, 66, {
    "core": bones_b,
    "voice": lambda s: s.line("bassoon", "Ab3:1.5 D4:1 Eb4:2.5 | F4:3 Eb4:2 | Db4:2.5 Bb3:2.5 | Eb4:4", .34, pan=-.2, bright=2200, space="hall"),
    "tread": tread(5, "D2", 4),
}, 3, DRY)
Section("bones", "c", 20, 66, {
    "core": bones_c,
    "voice": lambda s: s.line("violin", "Ab5:9 r:1 | G5:9", .08, pan=.3, layer=1, attack=2, release=2, bright=2600, over=.6, shape=SWELL, space="far"),
    "tread": tread(5, "D2", 4),
}, 3, DRY)

# ---- The caverns: C with a bright sixth, and someone's flute a long way ahead -------------------------------------

OPEN = [(0, 48), (8, 50), (15.9, 44)]
CAVERN = {**SPACES, "hall": (3.6, .6, 2300), "far": (5.0, 1.0, 2700)}


def caves(bass, fifths, harp):
    def play(s):
        low(s, "basses", bass, .28, bright=850)
        for part in fifths:
            low(s, "cello", part, .28, layer=1, pan=-.25, attack=.9, release=1.6, bright=1400)
        s.strike("harp", harp, .42, pan=.2, ring=3.3, space="far", bright=2300, loose=.015)

    return play


def flute(text, vel=.22):
    return lambda s: s.line("flute", text, vel, pan=-.15, attack=.12, release=.6, bright=2700, space="far")


Section("caves", "a", 16, OPEN, {
    "core": caves("C2:7.5 r:.5 | C2:7", ["G2:7.5 r:.5 | F2:7"], "C3:2 G3:1 D4:5 | Bb2:2 F3:1 C4:5"),
    "voice": flute("r:2 G4:1 C5:1 | D5:3 C5:1 | r:1 Bb4:.5 C5:.5 A4:2 | G4:3 r:1"),
    "tread": tread(4, "C2", 4),
}, 4.5, CAVERN)
Section("caves", "b", 16, OPEN, {
    "core": caves("Eb2:7.5 r:.5 | F1:7", ["Bb2:7.5 r:.5 | C3:7"], "Eb3:2 Bb3:1 D4:5 | F3:2 C4:1 A4:5"),
    "voice": flute("Eb5:2 D5:1 C5:1 | Bb4:3 G4:1 | A4:1 C5:1 F5:2 | D5:3 r:1"),
    "tread": tread(4, "C2", 4),
}, 4.5, CAVERN)
Section("caves", "c", 16, OPEN, {
    "core": caves("Ab1:7.5 r:.5 | G1:7", ["Ab2:7.5 r:.5 | G2:7", "Eb3:7.5 r:.5 | D3:7"], "Ab2:2 C4:1 G4:5 | G2:2 D4:1 A4:5"),
    "voice": lambda s: s.line("clarinet", "C4:2 Eb4:1 D4:1 | C4:4 | r:1 D4:1 G3:2 | A3:3 r:1", .30, pan=.3, attack=.12, release=.8, bright=1900, space="far"),
    "tread": tread(4, "C2", 4),
}, 4.5, CAVERN)

# ---- The drowned caves: the piano drops notes in the dark and waits for the water to finish with them --------------

DROWNED = [(0, 50), (8, 51), (15.9, 46)]


def water(parts, drops, deep):
    def play(s):
        for i, part in enumerate(parts):
            low(s, "cello", part, .34, layer=1, pan=-.4 + .25 * i, attack=.8, release=1.6, over=.6)
        s.strike("piano", drops, .24, ring=5, bright=3300, pan=.25, space="far", loose=.02)
        s.strike("piano", deep, .36, ring=8, bright=1300, pan=-.2, space="far")

    return play


def far_violin(text):
    return lambda s: s.line("violin", text, .10, pan=.4, layer=1, attack=1.8, release=2.2, bright=2600, over=.7, shape=SWELL, space="far")


def far_horn(text):
    return lambda s: s.line("horn", text, .27, pan=-.35, layer=1, attack=.15, release=1.2, bright=1500, space="far")


Section("deep_water", "a", 16, DROWNED, {
    "core": water(["C2:7.5 r:.5 | Ab2:7", "G2:7.5 r:.5 | C3:7", "r:1 Eb3:6.5 r:.5 | r:1 Eb3:6"],
                  "r:1 G5:1 Eb5:1 D5:5 | r:2 C5:1.5 Eb5:.5 G5:4", "C2:8 Ab1:8"),
    "voice": far_violin("r:9 G5:6"),
    "tread": tread(4, "C2", 4),
}, 5, CAVERN)
Section("deep_water", "b", 16, DROWNED, {
    "core": water(["F2:7.5 r:.5 | G2:7", "C3:7.5 r:.5 | D3:7", "r:1 Ab3:6.5 r:.5 | r:1 C4:3 B3:3"],
                  "r:1 Ab5:1 G5:1 F5:3 D5:2 | r:1 B4:2 D5:5", "F1:8 G1:8"),
    "voice": far_horn("C4:3 D4:1 | Eb4:3.5 r:.5 | D4:6"),
    "tread": tread(4, "C2", 4),
}, 5, CAVERN)
Section("deep_water", "c", 16, DROWNED, {
    "core": water(["C2:14.5", "G2:14.5", "r:1 D3:13"], "r:1 G5:1 Eb5:6 | r:4 D5:4*.16", "C2:16"),
    "voice": far_horn("r:4 G3:3 Ab3:1 | G3:6"),
    "tread": tread(4, "C2", 4),
}, 5, CAVERN)

# ---- The Black Hollows: hardly music, and never quite still -----------------------------------------------------

VAST = {**SPACES, "hall": (4.5, .7, 1900), "far": (6.0, 1.1, 2300)}


def hollows_a(s):
    low(s, "basses", "C2:7.5 r:.5 | C2:7", .34, bright=800)
    low(s, "tuba", "r:4 C2:3.5 r:.5 | Db2:4 C2:3", .22, bright=600)
    low(s, "cello", "G2:14.5", .24, layer=1, bright=1100)
    piano(s, "C1:8 Db1:8*.4", 1100)


def hollows_b(s):
    low(s, "basses", "Ab1:7.5 r:.5 | G1:7", .34, bright=800)
    low(s, "cello", "Eb2:7.5 r:.5 | D2:7", .30, layer=1, bright=1100)
    s.strike("harp", "r:3 C5:7*.16 B4:6*.13", .15, ring=3.4, pan=.5, space="far", bright=2300)
    piano(s, "Ab1:8 G1:8*.4", 1000)


def hollows_c(s):
    s.hit("thud", [(2, .5), (2.7, .3), (10, .4)], .5, pan=-.4, space="far", bright=300)
    low(s, "basses", "C2:14.5", .36, bright=750)
    low(s, "violas", "r:3 Db4:9", .12, pan=.4, attack=1.5, release=2.5, bright=1500, space="far")


Section("hollows", "a", 16, 42, {
    "core": hollows_a,
    "voice": lambda s: s.line("trombone", "G2:5.5 C3:2 r:.5 | D3:6", .27, pan=.2, layer=1, attack=.6, release=1.6, bright=900, space="far", shape=SWELL),
    "tread": tread(4, "C2", 4),
}, 6, VAST)
Section("hollows", "b", 16, 42, {
    "core": hollows_b,
    "voice": lambda s: s.line("horn", "r:2 Eb3:4 D3:2 | B2:6", .27, pan=-.3, layer=1, attack=.4, release=1.6, bright=1000, space="far", shape=SWELL),
    "tread": tread(4, "C2", 4),
}, 6, VAST)
Section("hollows", "c", 16, 42, {
    "core": hollows_c,
    "voice": lambda s: s.line("flute", "r:4 C4:5 Db4:1 C4:4", .22, pan=-.2, attack=.5, release=1.5, bright=1500, space="far", shape=SWELL),
    "tread": tread(4, "C2", 4),
}, 6, VAST)

# ---- Fights ---------------------------------------------------------------------------------------------------

BATTLE = {**SPACES, "near": (2.0, .34, 3000), "hall": (2.4, .42, 2600)}


def bowed(s, bars, accents, step, grow=(.8, 1.0)):
    """The cellos' short strokes, with their own octave above them, leaning on the accents."""
    count = 0
    total = sum(len(b.split()) for b in bars)
    for bar in bars:
        for j, p in enumerate(bar.split()):
            hard = j in accents
            v = (1.0 if hard else .6) * (grow[0] + (grow[1] - grow[0]) * count / total)
            if p != "r":
                from engine import note
                t = s.clock(count * step) + s.rng.normal(0, .006)
                s.put(note("spic", midi(p), .5, v, s.rng, 2 if hard else 1, release=.15, bright=2400 + 2400 * v), t, 1.0, -.2)
                s.put(note("spic", midi(p) + 12, .5, .5 * v, s.rng, 1, release=.15, bright=3300), t + .006, 1.0, .25)
            count += 1


def horns(s, text, vel=.75, start=0):
    s.line("horn", text, vel, start=start, pan=.3, layer=3, attack=.03, release=.3, bright=3000, late=-.03, space="hall")


def bones_of_brass(s, text, vel=.40):
    s.line("trombone", text, vel, pan=-.3, layer=2, attack=.06, release=.35, bright=1700, shape=PUSH, space="hall")


def high(s, text, vel=.42):
    s.line("violin", text, vel, pan=.35, layer=2, attack=.12, release=.3, bright=3600, space="hall")


# Stone floors: D minor, threes and threes and twos.
D1, D2 = "D2 D2 A2 D2 D2 Bb2 A2 F2", "D2 D2 D3 D2 D2 C3 A2 C3"
E1, E2 = "D2 D2 Bb2 D2 D2 Eb3 D2 G2", "D2 D2 Bb2 D2 D2 Eb3 G3 Eb3"


def stone_drums(s, notes, last=None):
    for i, p in enumerate(notes):
        beats = [(0, 1), (1.5, .6), (3, .75)] if i % 2 == 0 else [(0, .8), (1.5, .55), (3, .7), (3.5, .5)]
        if i == 3 and last == "roll":
            beats = [(k / 2, .4 + .08 * k) for k in range(8)]
        s.hit("timpani", [(i * 4 + b, v) for b, v in beats], .62, .1, "drums", p)
    s.hit("boom", [(0, 1), (4, .3), (8, .55), (12, .3)], .95, -.05, "drums", bright=1200)


def stone(bars, notes, last=None, bass=None, opening=False):
    def play(s):
        bowed(s, bars, (0, 3, 6), .5)
        stone_drums(s, notes, last)
        s.line("basses", bass, .34, attack=.05, release=.3, bright=900, space="hall")
        if opening:
            # The stroke that answers danger appearing.
            s.hit("boom", [(0, 1)], .9, 0, "drums", bright=1800)
            s.line("tuba", "D2:1.5", .5, attack=.02, release=.8, bright=1100, space="hall")
            s.line("trombone", "D3+A3:1.2", .4, layer=3, attack=.02, release=.6, bright=1900, space="hall")

    return play


def stone_a(s):
    bones_of_brass(s, "r:8 | D3+F3+A3:4 | Bb2+Eb3+G3:4", .36)


def stone_b(s):
    horns(s, "A3:3 D4:1 | Eb4:4 | F4:3 E4:1 | D4:3 r:1")
    bones_of_brass(s, "D3+F3+A3:4 | Bb2+Eb3+G3:4 | D3+F3+A3:4 | D3+A3:4")


def stone_c(s):
    horns(s, "F4:3 D4:1 | E4:2 D4:1 Bb3:1 | E4:4 | C#4:4")
    bones_of_brass(s, "Bb2+D3+F3:4 | G2+Bb2+E3:4 | A2+E3+G3:4 | A2+C#3+G3:4")
    high(s, "D5:4 | D5:2 E5:2 | E5:4 | G5:4")


def stone_d(s):
    high(s, "r:2 A4:1 Bb4:1 | A4:4 | r:2 D5:1 Eb5:1 | D5:4", .40)
    s.line("violas", "r:2 F4:1 G4:1 | F4:4 | r:2 A4:1 G4:1 | F4:4", .36, pan=-.1, attack=.1, release=.3, bright=2600, space="hall")


Section("fight_stone", "a", 16, 112, {"core": stone([D1, D2, D1, E1], ["D2"] * 4, bass="D2:4 D2:4 D2:4 D2:4", opening=True), "brass": stone_a}, 2.6, BATTLE)
Section("fight_stone", "b", 16, 112, {"core": stone([D1, E2, D1, D2], ["D2"] * 4, bass="D2:4 D2:4 D2:4 D2:4"), "brass": stone_b}, 2.6, BATTLE)
Section("fight_stone", "c", 16, 112, {
    "core": stone(["Bb2 Bb2 F3 Bb2 Bb2 D3 F3 D3", "G2 G2 D3 G2 G2 Bb2 D3 E3", "A2 A2 E3 A2 A2 G3 E3 C#3", "A2 Bb2 C#3 D3 E3 F3 G3 A3"],
                  ["Bb2", "G2", "A2", "A2"], "roll", "Bb1:4 G1:4 A1:4 A1:4"),
    "brass": stone_c}, 2.6, BATTLE)
Section("fight_stone", "d", 16, 112, {
    "core": stone(["D2 r r D2 r r Eb2 r", "D2 r r D2 r C2 r D2", "D2 r r D2 r r Eb2 r", "F2 r r Eb2 r r C2 C#2"], ["D2"] * 4, "roll", "D2:4 D2:4 D2:4 A1:4"),
    "brass": stone_d}, 2.6, BATTLE)

# Under the stone: C minor, rolling in triplets.
C1, C2 = "C2 G2 C3 Eb3 C3 G2 C2 G2 C3 D3 C3 G2", "C2 G2 C3 Eb3 G3 Eb3 C3 G2 Eb3 D3 C3 G2"
DB = "C2 Db3 F3 Ab3 F3 Db3 C2 Db3 F3 G3 F3 Db3"
AB, FM = "Ab2 C3 Eb3 Ab3 Eb3 C3 Ab2 C3 Eb3 G3 Eb3 C3", "F2 C3 F3 Ab3 F3 C3 F2 C3 F3 G3 F3 C3"
GG = "G2 D3 F3 Ab3 F3 D3 G2 B2 D3 F3 D3 B2"


def deep(bars, notes, bass, opening=False):
    def play(s):
        bowed(s, bars, (0, 6), 1 / 3)
        for i, p in enumerate(notes):
            beats = [(0, 1), (2, .75), (3.33, .4), (3.67, .55)] if i % 2 else [(0, 1), (1.67, .45), (2, .8)]
            s.hit("timpani", [(i * 4 + b, v) for b, v in beats], .66, .1, "drums", p)
        s.hit("boom", [(0, .9), (6, .4), (8, .6), (14, .45)], .9, -.05, "drums", bright=1000)
        s.line("basses", bass, .36, attack=.05, release=.3, bright=900, space="hall")
        if opening:
            s.hit("boom", [(0, 1)], .9, 0, "drums", bright=1800)
            s.line("tuba", "C2:1.5", .55, attack=.02, release=.9, bright=1000, space="hall")

    return play


def deep_brass(horn, bones, violins=None):
    def play(s):
        horns(s, horn, .7)
        bones_of_brass(s, bones)
        if violins:
            high(s, violins)

    return play


Section("fight_deep", "a", 16, 100, {"core": deep([C1, C2, DB, C1], ["C2"] * 4, "C2:4 C2:4 C2:4 C2:4", True),
                                     "brass": lambda s: bones_of_brass(s, "r:8 | Db3+F3+Ab3:4 | C3+Eb3+G3:4", .36)}, 2.8, BATTLE)
Section("fight_deep", "b", 16, 100, {"core": deep([C1, AB, FM, GG], ["C2", "Ab2", "F2", "G2"], "C2:4 Ab1:4 F1:4 G1:4"),
                                     "brass": deep_brass("G3:2 C4:1 D4:1 | Eb4:3 D4:1 | C4:2 Ab3:1 C4:1 | B3:4", "C3+Eb3+G3:4 | Ab2+C3+Eb3:4 | F2+C3+Ab3:4 | G2+D3+F3:4")}, 2.8, BATTLE)
Section("fight_deep", "c", 16, 100, {"core": deep([AB, AB, GG, GG], ["Ab2", "Ab2", "G2", "G2"], "Ab1:8 G1:8"),
                                     "brass": deep_brass("Eb4:2 C4:1 Ab3:1 | Eb4:2 F4:1 Eb4:1 | D4:4 | B3:2 D4:2", "Ab2+C3+Eb3:8 | G2+D3+F3:4 | G2+B2+F3:4", "C5:4 Eb5:4 D5:4 F5:4")}, 2.8, BATTLE)

# The Warden: the tune at a quarter of its pace, and a chain dragged under it.


def warden(roots, rattle, opening=False):
    def play(s):
        for i, p in enumerate(roots):
            beats = [(0, 1), (.75, .65), (2, .85), (3.5, .55)]
            s.hit("timpani", [(i * 4 + b, v) for b, v in beats], .62, .1, "drums", p)
            s.strike("piano", " ".join(f"{p}:{d}" for d in (".75", "1.25", "1.5", ".5")), .75, start=i * 4, ring=1.2, bright=1500, pan=-.1, space="hall")
            deepest = p[:-1] + str(int(p[-1]) - (1 if midi(p) > 41 else 0))
            s.line("basses", f"{deepest}:.7 {deepest}:1.2 {deepest}:1.4 {deepest}:.5", .42, start=i * 4, attack=.02, release=.2, bright=900, space="hall")
        for i, bar in enumerate(rattle):
            for k, p in enumerate(bar.split()):
                b = i * 4 + (1 if k < 4 else 2.75) + (k % 4) / 4
                s.strike("spic", f"{p}:.25", .5 + .1 * (k % 4), start=b, ring=.4, bright=3000, pan=.15)
        s.hit("boom", [(0, 1), (2, .4), (4, .5), (8, .9), (10, .4), (12, .5)], 1.0, -.05, "drums", bright=1100)
        if opening:
            s.hit("boom", [(0, 1), (.75, .7)], .8, 0, "drums", bright=1800)
            s.line("tuba", "D2:.7 D2:1.6", .6, attack=.02, release=.9, bright=1100, space="hall")

    return play


CHAIN = "D3 Eb3 D3 C#3 D3 F3 Eb3 D3"


def warden_a(s):
    bones_of_brass(s, "D3+A3:3.5 r:.5 | Bb2+Eb3:3.5 r:.5 | D3+F3+A3:4 | C#3+E3+G3:4", .42)


def warden_b(s):
    horns(s, "A3:4 | D4:4 | Eb4:4 | F4:2 Eb4:2", .85)
    bones_of_brass(s, "D3+F3:4 | Bb2+F3:4 | G2+Bb2+Eb3:4 | Bb2+D3:4", .42)
    s.line("tuba", "D2:4 | Bb1:4 | Eb2:4 | Bb1:4", .4, attack=.05, release=.3, bright=1000, space="hall")


def warden_c(s):
    horns(s, "E4:4 | E4:2 D4:1 C#4:1 | D4:4 | A3:3.5", .85)
    bones_of_brass(s, "A2+C#3+G3:4 | A2+E3+G3:4 | D3+F3+A3:4 | D3+F3:4", .42)
    high(s, "C#5:4 | G5:4 | F5:4 | D5:4", .45)


def warden_d(s):
    low(s, "violas", "D4+Eb4:7.5 r:.5 | C4+Db4:7", .3, attack=.6, bright=2200)
    high(s, "r:4 | A4:4 | Bb4:4 | C#5:4", .38)
    s.line("horn", "r:12 | A3:1 A3:1 A3:1.8", .7, pan=.3, layer=3, attack=.03, bright=2600, space="hall")


def warden_break(s):
    s.hit("timpani", [(b + k, .5 - .2 * k) for b in range(0, 12, 2) for k in (0, .33)], .6, .1, "drums", "D2")
    s.hit("timpani", [(12 + k / 3, .3 + .06 * k) for k in range(12)], .6, .1, "drums", "A2")
    for i in range(32):
        s.strike("spic", f"{'A2' if i % 8 else 'Bb2'}:.5", .22 + .016 * i, start=i / 2, ring=.4, bright=2400, pan=-.2)
    s.line("basses", "D2:8 A1:7.8", .4, attack=.1, release=.4, bright=850, space="hall")


Section("fight_warden", "a", 16, 88, {"core": warden(["D2", "Eb2", "D2", "C#2"], [CHAIN] * 4, True), "brass": warden_a}, 3, BATTLE)
Section("fight_warden", "b", 16, 88, {"core": warden(["D2", "Bb2", "Eb2", "Bb2"], [CHAIN, "D3 F3 D3 Bb2 D3 F3 E3 D3", "Eb3 G3 Eb3 D3 Eb3 G3 F3 Eb3", "D3 F3 D3 Bb2 Eb3 F3 G3 F3"]), "brass": warden_b}, 3, BATTLE)
Section("fight_warden", "c", 16, 88, {"core": warden(["A2", "A2", "D2", "D2"], ["A2 Bb2 A2 G2 A2 C#3 Bb2 A2"] * 2 + [CHAIN] * 2), "brass": warden_c}, 3, BATTLE)
Section("fight_warden", "d", 16, 88, {"core": warden_break, "brass": warden_d}, 3, BATTLE)

# ---- What is left standing, and what is not --------------------------------------------------------------------


def after(root, a, b, c):
    def play(s):
        s.hit("boom", [(0, .8)], 1, 0, "drums", bright=900)
        s.strike("piano", f"{root[:-1]}1:11", .6, ring=8, bright=1400, space="far")
        s.line("cello", f"{root}:11", .42, pan=-.1, layer=1, attack=.3, release=2.5, bright=1300, shape=([0, 1, 1.3], [1, .35, .1]), space="hall")
        s.line("cello", f"r:3 {a}:3 {b}:1 | {c}:4.5", .42, pan=.2, layer=1, attack=.2, release=1.6, bright=2200, space="hall")

    return play


Section("after_stone", "a", 12, [(0, 58), (11.9, 48)], {"core": after("D2", "A2", "D3", "E3")}, 4, HALLS)
Section("after_deep", "a", 12, [(0, 58), (11.9, 48)], {"core": after("C2", "G2", "C3", "D3")}, 4, HALLS)


def death(s):
    s.hit("thud", [(0, 1), (6, .5)], .9, 0, "far", bright=400)
    s.line("cello", "A2:1.5 D3:.5 E3:1 F3:2 E3:1 D3:5", .5, layer=1, attack=.12, release=2.5, bright=2300, space="hall")
    s.line("basses", "r:6 D2:5", .35, attack=.6, release=2.5, bright=800, space="hall")
    s.strike("piano", "r:6 D1:5", .5, ring=7, bright=1300, space="far")


Section("death", "a", 11, [(0, 56), (10.9, 44)], {"core": death}, 5, HALLS)
Section("heart", "a", 1, 58, {"core": lambda s: s.hit("thud", [(0, 1), (.34, .6)], 1.2, 0, "near", bright=150, ring=1)}, 1.2)
