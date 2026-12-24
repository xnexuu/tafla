#!/usr/bin/env python3
"""Build assets/headphones/list.gz, the models Tafla can search, from AutoEq's file names.

Run it without arguments to ask AutoEq's repository for its latest commit, or give it a checkout
of https://github.com/jaakkopasanen/AutoEq. No result file is read or downloaded.
"""

import gzip
import subprocess
import sys
import tempfile
import unicodedata
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUTPUT = ROOT / "assets/headphones/list.gz"
REPOSITORY = "https://github.com/jaakkopasanen/AutoEq.git"
SUFFIX = " ParametricEQ.txt"

ORDER = [
    "oratory1990/over-ear",
    "crinacle/GRAS 43AG-7 over-ear",
    "Kuulokenurkka/over-ear",
    "Super Review/over-ear",
    "Auriculares Argentina/over-ear",
    "kr0mka/over-ear",
    "Filk/over-ear",
    "RikudouGoku/over-ear",
    "Regan Cipher/over-ear",
    "Rtings/Bruel & Kjaer 5128 over-ear",
    "HypetheSonics/over-ear",
    "Rtings/HMS II.3 over-ear",
    "Innerfidelity/over-ear",
    "Headphone.com Legacy/over-ear",
    "crinacle/EARS + 711 over-ear",
    "oratory1990/in-ear",
    "HypetheSonics/GRAS RA0045 in-ear",
    "crinacle/711 in-ear",
    "Super Review/in-ear",
    "freeryder05/in-ear",
    "Harpo/in-ear",
    "kr0mka/in-ear",
    "Fahryst/in-ear",
    "RikudouGoku/in-ear",
    "Hi End Portable/in-ear",
    "Bakkwatan/in-ear",
    "Auriculares Argentina/in-ear",
    "ToneDeafMonk/in-ear",
    "Ted's Squig Hoard/in-ear",
    "Regan Cipher/in-ear",
    "Kazi/in-ear",
    "Jaytiss/in-ear",
    "DHRME/in-ear",
    "Filk/in-ear",
    "Rtings/Bruel & Kjaer 5128 in-ear",
    "crinacle/Bruel & Kjaer 4620 in-ear",
    "HypetheSonics/Bruel & Kjaer 5128 in-ear",
    "Rtings/HMS II.3 in-ear",
    "Innerfidelity/in-ear",
    "Headphone.com Legacy/in-ear",
    "oratory1990/earbud",
    "HypetheSonics/earbud",
    "Rtings/Bruel & Kjaer 5128 earbud",
    "Super Review/earbud",
    "kr0mka/earbud",
    "Regan Cipher/earbud",
    "Kazi/earbud",
    "Innerfidelity/earbud",
    "Rtings/HMS II.3 earbud",
    "Headphone.com Legacy/earbud",
]
RANK = {place: rank for rank, place in enumerate(ORDER)}


def git(folder, *arguments):
    done = subprocess.run(
        ["git", "-C", str(folder), *arguments], capture_output=True, text=True, encoding="utf-8"
    )
    if done.returncode != 0:
        sys.exit(done.stderr.strip() or f"cannot run git {arguments[0]}")
    return done.stdout.strip("\n")


def clean(name):
    kept = "".join(letter for letter in name if unicodedata.category(letter)[0] != "C")
    return " ".join(kept.split())


def model(name):
    return "".join(letter for letter in name.casefold() if letter.isalnum() or letter == "+")


def collect(paths):
    best = {}
    for path in paths:
        if not path.endswith(SUFFIX):
            continue
        parts = path.split("/")
        if len(parts) != 5:
            sys.exit(f"{path}: not results/source/rig/model/file")
        _, source, rig, folder, file = parts
        if file != folder + SUFFIX:
            sys.exit(f"{path}: not named after its model")
        rank = RANK.get(f"{source}/{rig}")
        if rank is None:
            sys.exit(f"{source}/{rig} has no place in ORDER, give it the one AutoEq does")
        place = f"{source}/{rig}/{folder}"
        if "\t" in place or "\n" in place:
            sys.exit(f"{path!r}: would break the list")
        name = clean(folder)
        entry = (rank, name, source, place)
        key = model(name)
        if key not in best or entry < best[key]:
            best[key] = entry
    return sorted(
        ((name, place) for _, name, _, place in best.values()),
        key=lambda entry: (entry[0].casefold(), entry[0]),
    )


def pack(models, revision):
    lines = [revision, *(f"{name}\t{place}" for name, place in models)]
    return gzip.compress("".join(f"{line}\n" for line in lines).encode("utf-8"), 9, mtime=0)


def build(checkout):
    revision = git(checkout, "rev-parse", "HEAD")
    listed = git(checkout, "ls-tree", "-r", "-z", "--name-only", "--full-tree", "HEAD", "results")
    models = collect(listed.split("\0"))
    if not models:
        sys.exit(f"{checkout} holds no parametric results")
    packed = pack(models, revision)
    OUTPUT.parent.mkdir(parents=True, exist_ok=True)
    OUTPUT.write_bytes(packed)
    print(f"headphones: {len(models)} models, {len(packed)} bytes, AutoEq {revision[:12]}")


def main():
    if len(sys.argv) > 1:
        build(Path(sys.argv[1]).absolute())
        return
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder:
        git(folder, "clone", "--depth=1", "--filter=blob:none", "--no-checkout", REPOSITORY, ".")
        build(Path(folder))


if __name__ == "__main__":
    main()
