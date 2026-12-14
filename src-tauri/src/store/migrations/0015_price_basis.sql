-- The price of a card on its cheapest or most expensive printing (`scryfall::price_basis`), by
-- oracle id: Scryfall gives it with one search for many cards (`prefer:eur-low`…). A cache like
-- `scryfall_cards`: deleting it loses nothing. `eur`/`usd` NULL: no printing has a price.
CREATE TABLE scryfall_price_basis (
    oracle_id  TEXT NOT NULL,
    basis      TEXT NOT NULL,
    eur        TEXT,
    usd        TEXT,
    fetched_at INTEGER NOT NULL,
    PRIMARY KEY (oracle_id, basis)
);
