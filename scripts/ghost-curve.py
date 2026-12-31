#!/usr/bin/env python3
"""The curve of the ghosts that fight (`table_engine::ghosts::curve`).

Counts, in the ten sample decks (`src/features/library/sample-lists.ts`, EDHREC's average decks),
how many lands, mana rocks, mana creatures and creatures of each cost a real Commander deck has,
and writes the average of the 99 cards of the library in
`src-tauri/crates/table_engine/assets/ghosts/curve.json`.

    python3 scripts/ghost-curve.py

It asks Scryfall for the cards (75 at a time, with a pause); the game itself never needs it.
"""

import json
import re
import time
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LISTS = ROOT / "src/features/library/sample-lists.ts"
OUT = ROOT / "src-tauri/crates/table_engine/assets/ghosts/curve.json"
CARDS = 99
# From this cost on, a creature counts as the most expensive one there is.
MAX_COST = 7


def decks() -> dict[str, list[tuple[int, str]]]:
    """The cards of each list, without the commander (it is not in the library)."""
    out = {}
    for name, text in re.findall(r"export const LIST_(\w+) = `(.*?)`", LISTS.read_text(), re.S):
        cards, commander = [], False
        for line in text.splitlines():
            if line.strip() in ("Commander", "Deck"):
                commander = line.strip() == "Commander"
                continue
            m = re.match(r"(\d+) (.+)", line.strip())
            if m and not commander:
                cards.append((int(m[1]), m[2]))
        out[name] = cards
    return out


def ask(names: list[str]) -> dict[str, dict]:
    found = {}
    for i in range(0, len(names), 75):
        body = {"identifiers": [{"name": n.split(" // ")[0]} for n in names[i : i + 75]]}
        req = urllib.request.Request(
            "https://api.scryfall.com/cards/collection",
            data=json.dumps(body).encode(),
            headers={
                "Content-Type": "application/json",
                "Accept": "application/json",
                "User-Agent": "deck-curve/1.0",
            },
        )
        with urllib.request.urlopen(req, timeout=30) as r:
            data = json.load(r)
        if data.get("not_found"):
            raise SystemExit(f"not found: {data['not_found']}")
        for c in data["data"]:
            found[c["name"].split(" // ")[0].lower()] = c
        time.sleep(0.6)
    return found


def kind(card: dict) -> str:
    """What the card is for the curve. A spell that looks for lands is «other»: the ghosts play one
    land per turn at most, never more."""
    front = card.get("card_faces", [card])[0]
    types = front.get("type_line") or card["type_line"]
    text = front.get("oracle_text") or card.get("oracle_text") or ""
    # Only what makes mana by itself, turn after turn: not a Treasure nor a ritual when it enters.
    mana = re.search(r"\{T\}[^:\n]*: Add", text) is not None
    if "Land" in types:
        return "land"
    cost = int(min(card["cmc"], MAX_COST))
    if "Creature" in types:
        if mana and cost <= 3:
            return "manaCreature"
        return f"creature{max(cost, 1)}"
    if "Artifact" in types and mana and cost <= 4:
        return "rock"
    return "other"


def main() -> None:
    lists = decks()
    cards = ask(sorted({n for d in lists.values() for _, n in d}))
    total: dict[str, float] = {}
    for deck in lists.values():
        size = sum(n for n, _ in deck)
        for n, name in deck:
            k = kind(cards[name.split(" // ")[0].lower()])
            total[k] = total.get(k, 0) + n * CARDS / size / len(lists)
    # Whole cards that add up to 99: the ones that lose the most on rounding down go up first, and
    # on a tie the creatures, which are what is seen on the table.
    total = {k: round(v, 6) for k, v in total.items()}
    whole = {k: int(v) for k, v in total.items()}
    for k in sorted(total, key=lambda k: (total[k] - int(total[k]), k != "other"), reverse=True):
        if sum(whole.values()) < CARDS:
            whole[k] += 1
    print({k: round(v, 2) for k, v in sorted(total.items())})
    OUT.write_text(
        json.dumps(
            {
                "source": "EDHREC average decks of ten commanders (src/features/library/sample-lists.ts)",
                "decks": len(lists),
                "average": {
                    "lands": whole.get("land", 0),
                    "rocks": whole.get("rock", 0),
                    "manaCreatures": whole.get("manaCreature", 0),
                    "creatures": [whole.get(f"creature{c}", 0) for c in range(1, MAX_COST + 1)],
                    "other": whole.get("other", 0),
                },
            },
            indent="\t",
        )
        + "\n"
    )


if __name__ == "__main__":
    main()
