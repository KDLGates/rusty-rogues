#!/usr/bin/env python3
"""Generate the game's sounds with the ElevenLabs Sound Effects API.

Reads every sound's prompt, duration and number of takes from
resources/audio.md, generates any that are missing in assets/sounds/, and logs
each new file in assets/sounds/CREDITS.md. Ambience tracks use loop mode.

Needs an ElevenLabs API key in the ELEVENLABS_API_KEY environment variable.
Uses only the Python standard library.

    python tools/generate_sounds.py --dry-run     # show the plan and credit cost
    python tools/generate_sounds.py               # generate whatever is missing
    python tools/generate_sounds.py --only hit step --force   # redo specific sounds
"""

import argparse
import datetime
import json
import os
import re
import sys
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SHEET = ROOT / "resources" / "audio.md"
SOUND_DIR = ROOT / "assets" / "sounds"
CREDITS = SOUND_DIR / "CREDITS.md"
API = "https://api.elevenlabs.io/v1"
OUTPUT_FORMAT = "mp3_44100_128"
# Measured on the free plan in October 2026: 10 credits a second for effects
# with a set duration (loops came in lower). Used only for the estimate.
CREDITS_PER_SECOND = 10
EXTENSIONS = ("wav", "mp3", "ogg")


def parse_sheet():
    """(name, seconds, takes, loop, prompt) for every sound in the prompt sheet."""
    sounds = []
    loop_section = False
    for line in SHEET.read_text(encoding="utf-8").splitlines():
        if line.startswith("## "):
            loop_section = line.startswith("## Ambience")
            continue
        cells = [c.strip() for c in line.strip().strip("|").split("|")]
        if len(cells) < 3 or not re.fullmatch(r"`[a-z_]+`", cells[0]):
            continue
        name = cells[0].strip("`")
        seconds = float(re.match(r"([\d.]+)\s*s", cells[1]).group(1))
        takes = 1
        if len(cells) == 4:
            match = re.search(r"(\d+)\s*takes", cells[2])
            takes = int(match.group(1)) if match else 1
        sounds.append((name, seconds, takes, loop_section, cells[-1]))
    return sounds


def file_names(name, takes):
    return [name] if takes == 1 else [f"{name}_{n}" for n in range(1, takes + 1)]


def exists(stem):
    return any((SOUND_DIR / f"{stem}.{ext}").exists() for ext in EXTENSIONS)


def request(key, method, path, body=None):
    data = json.dumps(body).encode() if body is not None else None
    req = urllib.request.Request(API + path, data=data, method=method)
    req.add_header("xi-api-key", key)
    if data is not None:
        req.add_header("Content-Type", "application/json")
    with urllib.request.urlopen(req, timeout=120) as response:
        return response.read()


def remaining_credits(key):
    try:
        info = json.loads(request(key, "GET", "/user/subscription"))
        return info["character_limit"] - info["character_count"], info.get("tier", "?")
    except (urllib.error.URLError, KeyError, ValueError):
        return None, None  # A key scoped to sound generation can't read this; carry on.


def generate(key, prompt, seconds, loop, influence):
    body = {
        "text": prompt,
        "duration_seconds": seconds,
        "prompt_influence": influence,
        "model_id": "eleven_text_to_sound_v2",
        "loop": loop,
    }
    return request(key, "POST", f"/sound-generation?output_format={OUTPUT_FORMAT}", body)


def log_credits(stems, plan):
    today = datetime.date.today().isoformat()
    rows = "".join(f"| `{stem}.mp3` | ElevenLabs Sound Effects API | {plan} | {today} | see audio.md | |\n" for stem in stems)
    text = CREDITS.read_text(encoding="utf-8")
    CREDITS.write_text(text.rstrip("\n") + "\n" + rows, encoding="utf-8")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--dry-run", action="store_true", help="show what would be generated and the credit cost")
    parser.add_argument("--only", nargs="+", metavar="NAME", help="limit to these sounds (e.g. hit step)")
    parser.add_argument("--force", action="store_true", help="regenerate files that already exist")
    parser.add_argument("--prompt-influence", type=float, default=0.5, help="0 to 1; higher follows the prompt more closely (default 0.5)")
    args = parser.parse_args()

    sounds = parse_sheet()
    if args.only:
        unknown = set(args.only) - {s[0] for s in sounds}
        if unknown:
            sys.exit(f"unknown sound(s): {', '.join(sorted(unknown))}")
        sounds = [s for s in sounds if s[0] in args.only]

    jobs = [
        (stem, seconds, loop, prompt)
        for name, seconds, takes, loop, prompt in sounds
        for stem in file_names(name, takes)
        if args.force or not exists(stem)
    ]
    cost = sum(round(seconds * CREDITS_PER_SECOND) for _, seconds, _, _ in jobs)
    print(f"{len(jobs)} file(s) to generate, about {cost} credits.")
    for stem, seconds, loop, _ in jobs:
        print(f"  {stem}.mp3  {seconds:g} s{'  (loop)' if loop else ''}")
    if args.dry_run or not jobs:
        return

    key = os.environ.get("ELEVENLABS_API_KEY")
    if not key:
        sys.exit("Set the ELEVENLABS_API_KEY environment variable first.")
    credits, tier = remaining_credits(key)
    if credits is not None:
        print(f"Plan: {tier}, {credits} credits left.")
        if credits < cost:
            sys.exit("Not enough credits for this run; use --only to generate part of it.")

    SOUND_DIR.mkdir(parents=True, exist_ok=True)
    made = []
    try:
        for i, (stem, seconds, loop, prompt) in enumerate(jobs, 1):
            print(f"[{i}/{len(jobs)}] {stem} ...", end=" ", flush=True)
            audio = generate(key, prompt, seconds, loop, args.prompt_influence)
            for ext in EXTENSIONS:  # Replace any older version of this take.
                (SOUND_DIR / f"{stem}.{ext}").unlink(missing_ok=True)
            (SOUND_DIR / f"{stem}.mp3").write_bytes(audio)
            made.append(stem)
            print(f"{len(audio) // 1024} KB")
    except urllib.error.HTTPError as e:
        print(f"\nElevenLabs returned HTTP {e.code}: {e.read().decode(errors='replace')[:500]}")
    finally:
        if made:
            log_credits(made, f"{tier or 'free'} plan")
            print(f"Generated {len(made)} file(s); logged in {CREDITS.relative_to(ROOT)}.")
    if len(made) < len(jobs):
        sys.exit(1)


if __name__ == "__main__":
    main()
