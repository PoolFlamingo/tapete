-- The prices on another printing, one row per card, printing and currency (`scryfall::price_basis`),
-- with where each price is from. 0015 (4.2.6) kept both currencies in one row without it; this is a
-- cache, so the old table is dropped and everything is asked for again.
DROP TABLE IF EXISTS scryfall_price_basis;
CREATE TABLE scryfall_price_basis (
    oracle_id  TEXT NOT NULL,
    pick       TEXT NOT NULL,
    currency   TEXT NOT NULL,
    price      TEXT,
    set_code   TEXT NOT NULL DEFAULT '',
    foil       INTEGER NOT NULL DEFAULT 0,
    collector  INTEGER NOT NULL DEFAULT 0,
    fetched_at INTEGER NOT NULL,
    PRIMARY KEY (oracle_id, pick, currency)
);
