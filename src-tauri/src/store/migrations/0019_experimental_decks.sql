-- Decks marked as experimental in their properties: their cards that are linked to nothing can be
-- written by hand (a card not released yet, a leak, an invention) and what a list names and is not
-- found goes in as a card of its own. Like the format, it does not touch `updated_at`.
ALTER TABLE decks ADD COLUMN experimental INTEGER NOT NULL DEFAULT 0;
