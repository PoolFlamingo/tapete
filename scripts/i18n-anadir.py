#!/usr/bin/env python3
"""Adds strings to the 15 dictionaries of an area, safely when several processes
do it at once (flock).

Usage:
    python3 scripts/i18n-anadir.py <area> <<'JSON'
    { "Source text in English": { "es": "…", "fr": "…", "de": "…", "it": "…",
        "pt": "…", "ro": "…", "pl": "…", "nl": "…", "ru": "…", "uk": "…",
        "ja": "…", "ko": "…", "zhs": "…", "zht": "…" } }
    JSON

`en` (the source) repeats the string. When the same English text needs two
translations, add a context to the key (`Storage##counter`): it is not shown. A plural (`{n}` that counts) takes, in
every language, an object `{ "one": …, "few": …, "many": …, "other": … }` with
that language's `Intl.PluralRules` categories; for English give it as `"en"`
(its `other` is the source). An existing key is left alone. Then `pnpm idiomas`
checks nothing is missing.
"""
import collections
import fcntl
import json
import pathlib
import sys

LANGS = ["es", "en", "fr", "de", "it", "pt", "ro", "pl", "nl", "ru", "uk", "ja", "ko", "zhs", "zht"]
RAIZ = pathlib.Path(__file__).resolve().parent.parent / "src" / "i18n"


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    area = sys.argv[1]
    nuevas = json.load(sys.stdin, object_pairs_hook=collections.OrderedDict)
    for clave, tr in nuevas.items():
        faltan = [l for l in LANGS if l != "en" and l not in tr]
        if faltan:
            sys.exit(f"«{clave}»: faltan {faltan}")
    with open(RAIZ / ".bloqueo", "w") as cerrojo:
        fcntl.flock(cerrojo, fcntl.LOCK_EX)
        for lang in LANGS:
            ruta = RAIZ / lang / f"{area}.json"
            if ruta.exists():
                d = json.loads(ruta.read_text(encoding="utf-8"), object_pairs_hook=collections.OrderedDict)
            else:
                d = collections.OrderedDict()
            for clave, tr in nuevas.items():
                if clave not in d:
                    d[clave] = tr.get("en", clave) if lang == "en" else tr[lang]
            ruta.write_text(json.dumps(d, ensure_ascii=False, indent="\t") + "\n", encoding="utf-8")
        fcntl.flock(cerrojo, fcntl.LOCK_UN)


main()
