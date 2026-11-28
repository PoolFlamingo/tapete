#!/usr/bin/env python3
"""The subset fonts of the seal in Japanese, Korean and Chinese (Tapete plan, Phase B).

The seal («Tapete · 非売品») goes in the card's language, and Montserrat has no ideograms
and no hangul. The whole Noto Sans JP/KR/SC/TC weigh 10 to 18 MB (the app downloads them
separately, `cjk_fonts.rs`); here they are subset to the characters of each language's seal
texts (`proxy-core/assets/sello/textos.json`) and pinned to weight 600: a few KB each,
embedded in the app so that the seal always comes out, whether or not it has downloaded the
CJK fonts.

The source ones are the same as `src-tauri/assets/letras-cjk.json` (fixed commit of
google/fonts and SHA-256 of each file): the result is reproducible.

Usage (needs fontTools; for example in a separate environment):
    python3 -m venv /tmp/ft && /tmp/ft/bin/pip install fonttools==4.55.3
    /tmp/ft/bin/python -I scripts/sello-letras.py <folder for the downloads>

If a ja, ko, zhs or zht text of `textos.json` changes, it has to be run again.
"""

import hashlib
import json
import pathlib
import sys
import urllib.request

from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

ROOT = pathlib.Path(__file__).resolve().parent.parent
CATALOG = ROOT / "src-tauri" / "assets" / "letras-cjk.json"
TEXTS = ROOT / "src-tauri" / "crates" / "proxy-core" / "assets" / "sello" / "textos.json"
OUTPUT = TEXTS.parent
REPO = "https://raw.githubusercontent.com/google/fonts"
WEIGHT = 600


def download(url: str, sha: str, target: pathlib.Path) -> bytes:
    if target.exists() and hashlib.sha256(target.read_bytes()).hexdigest() == sha:
        return target.read_bytes()
    with urllib.request.urlopen(url, timeout=120) as r:
        data = r.read()
    actual = hashlib.sha256(data).hexdigest()
    if actual != sha:
        sys.exit(f"{url}: SHA-256 {actual}, expected {sha}")
    target.write_bytes(data)
    return data


def main() -> None:
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    downloads = pathlib.Path(sys.argv[1])
    downloads.mkdir(parents=True, exist_ok=True)
    catalog = json.loads(CATALOG.read_text())
    texts = json.loads(TEXTS.read_text())
    base = f"{REPO}/{catalog['commit']}/{catalog['base']}"

    for font in catalog["letras"]:
        lang = font["lang"]
        source = downloads / pathlib.Path(font["ruta"]).name
        download(base + font["ruta"], font["sha256"], source)
        ttf = TTFont(source)
        ttf = instancer.instantiateVariableFont(ttf, {"wght": WEIGHT})
        characters = set(texts["carta"][lang]) | set(texts["hoja"][lang])
        options = subset.Options()
        options.layout_features = ["*"]
        options.name_IDs = ["*"]
        options.notdef_outline = True
        options.hinting = False
        subsetter = subset.Subsetter(options)
        subsetter.populate(unicodes=sorted(ord(c) for c in characters))
        subsetter.subset(ttf)
        target = OUTPUT / f"sello-{lang}.ttf"
        ttf.save(target)
        print(f"{target.name}: {target.stat().st_size} bytes, {len(characters)} characters")

    license_entry = catalog["licencia"]
    data = download(base + license_entry["ruta"], license_entry["sha256"], downloads / "OFL.txt")
    (OUTPUT / "Noto-CJK-LICENSE.txt").write_bytes(data)


if __name__ == "__main__":
    main()
