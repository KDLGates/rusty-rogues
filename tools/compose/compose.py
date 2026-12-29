#!/usr/bin/env python3
"""Plays the soundtrack in `pieces.py` into `assets/music/`, for the game to put together as a run goes.

    python tools/compose/compose.py                 every section (needs numpy, and ffmpeg with libvorbis)
    python tools/compose/compose.py town halls      only these sets

`music.json` lists what was made: for each set its sections in order, how long each lasts before the next may
follow, and its stems. The recordings are fetched on the first run (see `engine.py`).
"""

import json
import os
import subprocess
import sys
import zlib
from concurrent.futures import ProcessPoolExecutor

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import engine  # noqa: E402
import pieces  # noqa: E402

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "assets", "music")
# Average level of each set, all its stems together, in dB.
LOUD = {"town": -22, "fight_stone": -17.5, "fight_deep": -17.5, "fight_warden": -17, "death": -20, "heart": -24}


def play(i):
    sec = pieces.SECTIONS[i]
    out = {}
    for name, part in sec.stems.items():
        stem = engine.Stem(sec.clock, sec.beats, sec.tail, zlib.crc32(f"{sec.set}/{sec.name}/{name}".encode()))
        part(stem)
        out[name] = stem.mix(sec.spaces).astype(np.float32)
    return i, out


def write(x, path):
    peak = np.abs(x).max()
    if peak > 0.7:
        x = np.where(np.abs(x) > 0.7, np.sign(x) * (0.7 + 0.27 * np.tanh((np.abs(x) - 0.7) / 0.27)), x)
    cmd = ["ffmpeg", "-y", "-loglevel", "error", "-f", "f32le", "-ar", str(engine.SR), "-ac", "2", "-i", "-"]
    cmd += ["-map_metadata", "-1", "-fflags", "+bitexact", "-flags:a", "+bitexact", "-c:a", "libvorbis", "-q:a", "3", path]
    subprocess.run(cmd, input=x.astype("<f4").tobytes(), check=True)
    return peak


def main():
    wanted = [a for a in sys.argv[1:] if not a.startswith("-")]
    chosen = [i for i, s in enumerate(pieces.SECTIONS) if not wanted or s.set in wanted]
    for name in engine.PACKS:
        engine.pack(name)
    os.makedirs(OUT, exist_ok=True)
    listing = os.path.join(OUT, "music.json")
    made = {}
    if wanted and os.path.exists(listing):
        made = json.load(open(listing))
    with ProcessPoolExecutor(os.cpu_count()) as pool:
        played = dict(pool.map(play, chosen))
    for set_ in dict.fromkeys(pieces.SECTIONS[i].set for i in chosen):
        ids = [i for i in chosen if pieces.SECTIONS[i].set == set_]
        # One gain for the whole set, so its sections keep their weight against each other.
        power, frames = 0.0, 0
        for i in ids:
            sec, stems = pieces.SECTIONS[i], played[i]
            body = int(sec.clock(sec.beats) * engine.SR)
            whole = sum(x for n, x in stems.items() if n not in ("tread", "bell"))[:body]
            power, frames = power + float((whole.astype(np.float64) ** 2).sum()), frames + whole.size
        gain = 10 ** (LOUD.get(set_, -23) / 20) / np.sqrt(power / frames)
        made[set_] = []
        for i in ids:
            sec = pieces.SECTIONS[i]
            levels = []
            for name, x in played[i].items():
                x = x * gain
                peak = write(x, os.path.join(OUT, f"{set_}_{sec.name}_{name}.ogg"))
                body = x[: int(sec.clock(sec.beats) * engine.SR)]
                levels.append(f"{name} {20 * np.log10(np.sqrt((body**2).mean()) + 1e-9):.0f}/{peak:.2f}")
            seconds = round(sec.clock(sec.beats), 3)
            made[set_].append({"name": sec.name, "seconds": seconds, "bars": sec.beats // sec.bar or 1, "stems": list(sec.stems)})
            print(f"{set_:13}{sec.name} {seconds:6.1f}s  {'  '.join(levels)}")
    order = list(dict.fromkeys(s.set for s in pieces.SECTIONS))
    with open(listing, "w") as f:
        json.dump({k: made[k] for k in order if k in made}, f, indent=1)
        f.write("\n")


if __name__ == "__main__":
    main()
