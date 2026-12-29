"""Plays written music on recorded instruments: the sampler, the room and the clock behind `compose.py`.

Every recording is public domain (CC0). They are fetched once from npm, checked against the hashes below and
kept in a cache outside the repository; only the finished music is committed.
"""

import glob
import hashlib
import json
import os
import re
import subprocess
import tarfile
import urllib.request

import numpy as np

SR = 44100
CACHE = os.environ.get("COMPOSE_CACHE", os.path.expanduser("~/.cache/rusty-rogues-samples"))
PACKS = {
    "@minicut/music-samples-1": "1.0.0",
    "@minicut/music-samples-2": "1.0.0",
    "@kition/resource-instruments-guitar": "1.0.0",
    "tiny-orchestra": "0.2.0",
}

STEPS = {"C": 0, "C#": 1, "D": 2, "D#": 3, "E": 4, "F": 5, "F#": 6, "G": 7, "G#": 8, "A": 9, "A#": 10, "B": 11}


def midi(name):
    m = re.fullmatch(r"([A-G])([#b]?)(-?\d)", name)
    return STEPS[m[1]] + {"#": 1, "b": -1, "": 0}[m[2]] + 12 * (int(m[3]) + 1)


# ---- the recordings ------------------------------------------------------------------------------------------


def pack(name):
    """The folder a sample pack is unpacked in, fetching it the first time."""
    version = PACKS[name]
    home = os.path.join(CACHE, name.replace("/", "_") + "-" + version)
    if not os.path.isdir(home):
        url = f"https://registry.npmjs.org/{name}/-/{name.split('/')[-1]}-{version}.tgz"
        data = urllib.request.urlopen(url).read()
        with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "sha256.json")) as f:
            want = json.load(f)[name]
        got = hashlib.sha256(data).hexdigest()
        if got != want:
            raise SystemExit(f"{name}: the download is not the one these pieces were made with ({got})")
        os.makedirs(CACHE, exist_ok=True)
        tgz = home + ".tgz"
        with open(tgz, "wb") as f:
            f.write(data)
        with tarfile.open(tgz) as t:
            t.extractall(home + ".part", filter="data")
        os.rename(home + ".part", home)
        os.remove(tgz)
    return os.path.join(home, "package")


def read(path, rate=SR):
    out = subprocess.run(
        ["ffmpeg", "-loglevel", "error", "-i", path, "-ar", str(rate), "-ac", "2", "-f", "f32le", "-"],
        capture_output=True,
        check=True,
    ).stdout
    return np.frombuffer(out, np.float32).reshape(-1, 2).astype(np.float64)


def trim(x):
    loud = np.abs(x).max(1)
    return x[max(0, int(np.argmax(loud > 0.02 * loud.max())) - 200) :]


class Zone:
    def __init__(self, root, layer, audio, loop=None):
        self.root, self.layer, self.audio, self.loop = root, layer, audio, loop


def _bank(folder, pattern, fix=()):
    zones = []
    for p in sorted(glob.glob(folder)):
        m = re.search(pattern, os.path.basename(p))
        root = STEPS[m[1]] + 12 * (int(m[2]) + 2)
        # Two notes are named an octave below what was played.
        zones.append(Zone(root + (12 if root in fix else 0), int(m[3]), trim(read(p))))
    return zones


def _load(name):
    one = lambda: pack("@minicut/music-samples-1") + "/VSCO-2-CE/"
    two = lambda: pack("@minicut/music-samples-2") + "/VSCO-2-CE/"
    named = r"_([A-G]#?)(\d)_v(\d)"
    if name == "cello":
        return _bank(two() + "Strings/Cello Section/susvib/*.wav", named)
    if name == "spic":
        return _bank(two() + "Strings/Cello Section/spic/*.wav", named)
    if name == "violin":
        return _bank(two() + "Strings/Violin Section/susVib/*.wav", named)
    if name == "horn":
        return _bank(one() + "Brass/F Horn/sus/*.wav", named, (33,))
    if name == "trombone":
        return _bank(one() + "Brass/Tenor Trombone/sus/*.wav", named, (34,))
    if name == "piano":
        files = glob.glob(one() + "Keys/Upright Piano/*") + glob.glob(two() + "Keys/Upright Piano/*")
        return [Zone(21 + 2 * int(p[-7:-4]), 1, trim(read(p))) for p in sorted(files)]
    if name == "timpani":
        return [Zone(41.46, 1, trim(read(two() + f"Percussion/Timpani/Timpani1_Hit_v3_rr{r}_Sum.wav"))) for r in (1, 2)]
    if name in ("boom", "thud"):
        kind = "fff" if name == "boom" else "mp"
        return [Zone(36, 1, trim(read(p))) for p in sorted(glob.glob(two() + f"VSCO 1 Percussion/drums/bass/bdrum_{kind}_*"))]
    if name == "guitar":
        folder = pack("@kition/resource-instruments-guitar") + "/instruments/guitar/"
        audio = read(folder + "guitar.opus", 48000)
        zones = []
        for z in json.load(open(folder + "guitar.json"))["zones"]:
            x = audio[z["start"] : z["end"]] * z["gain"]
            at = np.arange(0, len(x) - 1, 48000 / SR)
            x = np.stack([np.interp(at, np.arange(len(x)), x[:, c]) for c in (0, 1)], 1)
            zones.append(Zone(z["root"], 1, x))
        return zones
    folder = pack("tiny-orchestra") + "/samples/"
    entry = json.load(open(folder + "manifest.json"))["instruments"][name]
    zones = []
    for s in entry["samples"]:
        x = read(folder + s["file"])[int(s.get("offset", 0) * SR) :]
        loop = None
        if "loopStart" in s:
            loop = [int((s[k] - s.get("offset", 0)) * SR) for k in ("loopStart", "loopEnd")]
        zones.append(Zone(s.get("midi", 60), 1, x, loop))
    return zones


STRUCK = {"guitar", "harp", "celliPizz", "marimba", "timpani", "boom", "thud", "woodblock", "cymbal", "timpaniRoll", "spic"}
_loaded = {}


def instrument(name):
    if name not in _loaded:
        zones = _load(name)
        for z in zones:
            if name == "guitar":
                continue  # Its makers levelled it already.
            if name in STRUCK:
                z.audio = z.audio * (0.35 / np.abs(z.audio).max())
            else:
                head = z.audio[: int(1.5 * SR)]
                z.audio = z.audio * (0.08 / np.sqrt((head**2).mean()))
        _loaded[name] = zones
    return _loaded[name]


# ---- sound ---------------------------------------------------------------------------------------------------


def _filter(x, gain):
    n = 1 << int(np.ceil(np.log2(len(x) + 1)))
    return np.fft.irfft(np.fft.rfft(x, n, axis=0) * gain(np.fft.rfftfreq(n, 1 / SR))[:, None], n, axis=0)[: len(x)]


def dull(x, hz):
    return _filter(x, lambda f: 1 / np.sqrt(1 + (f / hz) ** 4))


def thin(x, hz):
    return _filter(x, lambda f: 1 / np.sqrt(1 + (hz / np.maximum(f, 0.1)) ** 4))


def note(name, pitch, seconds, vel, rng, layer=None, attack=0.0, release=0.25, bright=None, shape=None):
    zones = instrument(name)
    layers = sorted({z.layer for z in zones})
    want = layer or layers[min(len(layers) - 1, int(vel * len(layers)))]
    fits = [z for z in zones if z.layer == want] or zones
    near = min(abs(z.root - pitch) for z in fits)
    fits = [z for z in fits if abs(z.root - pitch) <= near + 0.01]
    z = fits[rng.integers(len(fits))]
    step = 2 ** ((pitch - z.root) / 12)
    n = int((seconds + release) * SR)
    if not z.loop:
        n = min(n, int((len(z.audio) - 2) / step))
    at = np.arange(n) * step
    if z.loop:
        a, b = z.loop
        at = np.where(at >= b, a + (at - a) % (b - a), at)
        at = np.minimum(at, len(z.audio) - 2.001)
    i = at.astype(int)
    f = (at - i)[:, None]
    y = z.audio[i] * (1 - f) + z.audio[i + 1] * f
    t = np.arange(n) / SR
    env = np.cos(np.clip((t - (n / SR - release)) / release, 0, 1) * np.pi / 2) ** 2
    if attack:
        env *= np.clip(t / attack, 0, 1) ** 0.7
    if shape:
        env *= np.interp(t / max(seconds, 0.01), *shape)
    if z.loop and seconds > 1:
        # A player's breath and bow are never quite even.
        k = np.arange(0, seconds + release + 0.5, 0.35)
        env *= np.interp(t, k, 1 + rng.normal(0, 0.05, len(k)))
    y = y * env[:, None] * vel
    return dull(y, bright) if bright else y


def room(x, seconds, wet, dark=3000, seed=1):
    """Puts `x` in a stone room: a dense, darkening tail with a few early reflections."""
    r = np.random.default_rng(seed)
    n = int(seconds * 1.3 * SR)
    t = np.arange(n) / SR
    f = np.fft.rfftfreq(n, 1 / SR)
    echo = np.zeros((n, 2))
    for lo, hi, k, g in ((60, 250, 1.0, 1), (250, 1000, 1.0, 1), (1000, 3000, 0.75, 1), (3000, 9000, 0.42, 0.6)):
        band = np.fft.irfft(np.fft.rfft(r.normal(size=(n, 2)), axis=0) * ((f >= lo) & (f < hi))[:, None], n, axis=0)
        echo += band * np.exp(-6.9 * t / (seconds * k))[:, None] * g
    echo *= np.clip(t / 0.03, 0, 1)[:, None]
    for _ in range(9):
        echo[int(r.uniform(0.007, 0.06) * SR)] += r.uniform(0.4, 1, 2) * 3 * np.sign(r.normal())
    echo = dull(echo, dark)
    echo /= np.sqrt((echo**2).sum(0))
    size = 1 << int(np.ceil(np.log2(len(x) + n)))
    out = np.fft.irfft(np.fft.rfft(x, size, axis=0) * np.fft.rfft(echo, size, axis=0), size, axis=0)[: len(x)]
    late = int(0.02 * SR)
    out = np.concatenate([np.zeros((late, 2)), out[:-late]])
    return x * (1 - wet * 0.4) + out * wet


class Clock:
    """Beats to seconds through a tempo map of (beat, bpm), sliding between marks."""

    def __init__(self, marks, beats):
        self.b = np.arange(0, beats + 16, 1 / 48)
        q = np.interp(self.b, *zip(*marks))
        self.t = np.concatenate([[0], np.cumsum(60 / q[:-1] / 48)])

    def __call__(self, beat):
        return float(np.interp(beat, self.b, self.t))


def parse(text):
    """`A4:1.5 r:1 | D4+F4:2*.5`: pitches, beats, and a velocity where it differs. Bars are for the reader."""
    beat, out = 0.0, []
    for word in text.replace("|", " ").split():
        pitch, length = word.split(":")
        vel = None
        if "*" in length:
            length, vel = length.split("*")
        if pitch != "r":
            for p in pitch.split("+"):
                out.append((beat, midi(p), float(length), float(vel) if vel else None))
        beat += float(length)
    return out, beat


BREATH = ([0, 0.25, 0.6, 1, 1.2], [0.55, 0.85, 1, 0.7, 0.5])
SWELL = ([0, 0.5, 0.8, 1.2], [0.3, 1, 0.75, 0.3])
PUSH = ([0, 0.1, 0.5, 1, 1.1], [0.9, 1, 0.6, 1.05, 0.8])


class Stem:
    """One layer of a section: everything in it sounds, or fades, together."""

    def __init__(self, clock, beats, tail, seed):
        self.clock, self.beats = clock, beats
        self.dry = {}
        self.n = int((clock(beats) + tail) * SR)
        self.rng = np.random.default_rng(seed)

    def put(self, x, seconds, gain=1.0, pan=0.0, space="near"):
        bus = self.dry.setdefault(space, np.zeros((self.n, 2)))
        i = max(0, int(seconds * SR))
        x = x[: max(0, self.n - i)]
        a = (pan + 1) * np.pi / 4
        bus[i : i + len(x)] += x * np.array([np.cos(a), np.sin(a)]) * 1.414 * gain

    def line(self, name, text, vel, start=0.0, pan=0.0, space="near", over=0.1, attack=0.09, release=0.3, shape=BREATH,
             layer=None, late=0.0, bright=None):
        """A sung line: each note runs a little into the next."""
        for b, p, d, v in parse(text)[0]:
            b += start
            t = self.clock(b) + late + self.rng.normal(0, 0.012)
            seconds = self.clock(b + d) - self.clock(b) + over
            curve = shape if d >= 1.5 else None
            loud = (v or vel) * self.rng.uniform(0.93, 1.05)
            self.put(note(name, p, seconds, loud, self.rng, layer, attack, release, bright, curve), t, 1, pan, space)

    def strike(self, name, text, vel, start=0.0, pan=0.0, space="near", ring=2.0, bright=2500, loose=0.008):
        """Plucked and struck notes, left to ring; quieter ones are duller."""
        for b, p, d, v in parse(text)[0]:
            v = (v or vel) * self.rng.uniform(0.9, 1.08)
            t = self.clock(b + start) + self.rng.normal(0, loose)
            x = note(name, p, max(ring, self.clock(b + d) - self.clock(b)), v, self.rng, release=0.6,
                     bright=bright * (0.55 + 0.75 * v))
            self.put(x, t, 1, pan + (p - 60) / 200, space)

    def hit(self, name, beats, vel, pan=0.0, space="near", pitch=None, bright=1400, ring=2.2):
        """Drums: `beats` is a list of (beat, how hard)."""
        for b, v in beats:
            p = midi(pitch) if pitch else instrument(name)[0].root
            t = self.clock(b) + self.rng.normal(0, 0.004)
            self.put(note(name, p, ring, vel * v, self.rng, release=0.6, bright=bright), t, 1, pan, space)

    def mix(self, spaces):
        out = np.zeros((self.n, 2))
        for i, (space, bus) in enumerate(sorted(self.dry.items())):
            out += room(bus, *spaces[space], seed=i + 1)
        end = int(1.0 * SR)
        out[-end:] *= (np.cos(np.linspace(0, np.pi / 2, end)) ** 2)[:, None]
        return thin(out, 30)
