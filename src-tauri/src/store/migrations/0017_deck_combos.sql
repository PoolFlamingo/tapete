-- The combos a list of cards has (`combos`), as the server or Commander Spellbook gave them, by the
-- fingerprint of its cards and commanders: two equal decks share them. A cache: deleting it loses
-- nothing.
CREATE TABLE deck_combos (
    fingerprint TEXT PRIMARY KEY,
    combos      TEXT NOT NULL,
    as_of       TEXT,
    fetched_at  INTEGER NOT NULL
);
-- The combos a person said they do not mean in a deck: they do not count for its bracket. Apart
-- from the deck, like its tags: it does not touch `updated_at`.
CREATE TABLE deck_dismissed_combos (
    deck_id  TEXT NOT NULL REFERENCES decks(id) ON DELETE CASCADE,
    combo_id TEXT NOT NULL,
    PRIMARY KEY (deck_id, combo_id)
);
