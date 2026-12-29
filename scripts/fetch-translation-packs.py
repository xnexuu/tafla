#!/usr/bin/env python3

import base64
import gzip
import hashlib
import json
import sys
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUTPUT = ROOT / "crates" / "translate" / "src" / "packs.tsv"
BUCKET = "https://storage.googleapis.com/moz-fx-translations-data--303e-prod-translations-data"
LANGUAGES = "ca cs de es fa fr id it ja ko pl pt ru sq tr uk vi zh zh_hant".split()
SIZES = ["base-memory", "tiny", "base"]
NAMES = {
    "model": "model.bin",
    "vocab": "vocab.spm",
    "srcVocab": "source.spm",
    "trgVocab": "target.spm",
}


def fetch(path):
    with urllib.request.urlopen(f"{BUCKET}/{path}", timeout=180) as answer:
        data = answer.read()
        hashes = ",".join(answer.headers.get_all("x-goog-hash") or [])
    md5 = base64.b64encode(hashlib.md5(data).digest()).decode()
    if f"md5={md5}" not in hashes.replace(" ", ""):
        sys.exit(f"packs: {path} arrived damaged")
    return gzip.decompress(data)


def pick(models):
    released = [m for m in models if (m["releaseStatus"] or "").startswith("Release")]
    return min(released, key=lambda model: SIZES.index(model["architecture"]))


def main():
    if len(sys.argv) != 2:
        sys.exit("usage: fetch-translation-packs.py <folder for the packs>")
    folder = Path(sys.argv[1])
    with urllib.request.urlopen(f"{BUCKET}/db/models.json", timeout=60) as answer:
        models = json.load(answer)["models"]
    rows = []
    for language in LANGUAGES:
        for pair in (f"{language}-en", f"en-{language}"):
            files = pick(models[pair])["files"]
            for kind, name in NAMES.items():
                if not files.get(kind):
                    continue
                place = folder / pair / name
                if not place.exists():
                    place.parent.mkdir(parents=True, exist_ok=True)
                    place.write_bytes(fetch(files[kind]["path"]))
                data = place.read_bytes()
                digest = hashlib.sha256(data).hexdigest()
                if files[kind].get("uncompressedHash", digest) != digest:
                    sys.exit(f"packs: {pair}/{name} is not the file in the registry")
                rows.append(f"{pair}\t{name}\t{len(data)}\t{digest}")
    OUTPUT.write_text("\n".join(rows) + "\n", encoding="utf-8", newline="\n")
    print(f"packs: {len(rows)} files")


if __name__ == "__main__":
    main()
