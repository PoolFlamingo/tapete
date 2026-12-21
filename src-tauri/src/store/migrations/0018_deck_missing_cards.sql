-- The cards of the written list that were not found when it was loaded (new or not released yet):
-- they are not in the deck, only their name is known. A game created with "Play with unidentified
-- cards" plays them. One row per copy; apart from the deck, like its tags: it does not touch
-- `updated_at`.
CREATE TABLE deck_missing_cards (
    deck_id  TEXT NOT NULL REFERENCES decks(id) ON DELETE CASCADE,
    id       TEXT NOT NULL,
    name     TEXT NOT NULL,
    section  TEXT NOT NULL,
    position INTEGER NOT NULL,
    PRIMARY KEY (deck_id, id)
);
