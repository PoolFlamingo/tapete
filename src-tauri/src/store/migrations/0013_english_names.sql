-- English names for the tables, columns and stored values that were Spanish (4.1.2).
-- Runs inside the migration transaction: either everything changes or nothing does.
-- JSON kept in columns is not rewritten: the code reads both spellings.

-- Game lists.
ALTER TABLE deck_listas RENAME TO deck_game_lists;
ALTER TABLE deck_game_lists RENAME COLUMN nombre TO name;
ALTER TABLE deck_game_lists RENAME COLUMN comandantes TO commanders;
ALTER TABLE deck_game_lists RENAME COLUMN cartas TO cards;

-- Game history.
ALTER TABLE partidas RENAME TO games;
ALTER TABLE games RENAME COLUMN empezada TO started;
ALTER TABLE games RENAME COLUMN terminada TO finished;
ALTER TABLE games RENAME COLUMN formato TO format;
ALTER TABLE games RENAME COLUMN modo TO mode;
ALTER TABLE games RENAME COLUMN jugadores TO players;
ALTER TABLE games RENAME COLUMN ganadores TO winners;
ALTER TABLE games RENAME COLUMN como TO how;
ALTER TABLE games RENAME COLUMN nota TO note;
ALTER TABLE games RENAME COLUMN rondas TO rounds;
ALTER TABLE games RENAME COLUMN duracion_ms TO duration_ms;
ALTER TABLE games RENAME COLUMN version_catalogo TO catalog_version;
ALTER TABLE games RENAME COLUMN registro TO log;
DROP INDEX partidas_terminada;
CREATE INDEX games_finished ON games(finished DESC);

ALTER TABLE partida_decks RENAME TO game_decks;
ALTER TABLE game_decks RENAME COLUMN partida_id TO game_id;
ALTER TABLE game_decks RENAME COLUMN jugador TO player;
ALTER TABLE game_decks RENAME COLUMN puesto TO placing;
DROP INDEX partida_decks_deck;
CREATE INDEX game_decks_deck ON game_decks(deck_id);

ALTER TABLE partida_imagenes RENAME TO game_images;
ALTER TABLE game_images RENAME COLUMN partida_id TO game_id;
DROP INDEX partida_imagenes_sha;
CREATE INDEX game_images_sha ON game_images(sha);

-- Deck lineage.
ALTER TABLE deck_linaje RENAME TO deck_lineage;
ALTER TABLE deck_lineage RENAME COLUMN linaje TO lineage;
ALTER TABLE deck_lineage RENAME COLUMN actualizado TO updated_at;
DROP INDEX deck_linaje_linaje;
CREATE INDEX deck_lineage_lineage ON deck_lineage(lineage);

DROP INDEX deck_cards_orden;
CREATE INDEX deck_cards_position ON deck_cards(deck_id, position);

-- Friends.
ALTER TABLE amigos_mensajes RENAME TO friend_messages;
ALTER TABLE friend_messages RENAME COLUMN amigo TO friend;
ALTER TABLE friend_messages RENAME COLUMN mio TO mine;
ALTER TABLE friend_messages RENAME COLUMN tipo TO kind;
ALTER TABLE friend_messages RENAME COLUMN texto TO body;
ALTER TABLE friend_messages RENAME COLUMN enviado TO sent;
ALTER TABLE friend_messages RENAME COLUMN orden TO received_order;
ALTER TABLE friend_messages RENAME COLUMN estado TO status;
ALTER TABLE friend_messages RENAME COLUMN id_cliente TO client_id;
ALTER TABLE friend_messages RENAME COLUMN id_servidor TO server_id;
DROP INDEX amigos_mensajes_amigo;
DROP INDEX amigos_mensajes_cliente;
DROP INDEX amigos_mensajes_servidor;
CREATE INDEX friend_messages_friend ON friend_messages(friend, received_order);
CREATE UNIQUE INDEX friend_messages_client ON friend_messages(client_id)
    WHERE client_id IS NOT NULL;
CREATE UNIQUE INDEX friend_messages_server ON friend_messages(server_id)
    WHERE server_id IS NOT NULL AND mine = 0;
UPDATE friend_messages SET kind = CASE kind
    WHEN 'texto' THEN 'text'
    WHEN 'invitacion' THEN 'invitation'
    ELSE kind END;
UPDATE friend_messages SET status = CASE status
    WHEN 'pendiente' THEN 'pending'
    WHEN 'enviado' THEN 'sent'
    WHEN 'entregado' THEN 'delivered'
    WHEN 'fallido' THEN 'failed'
    WHEN 'recibido' THEN 'received'
    ELSE status END;

ALTER TABLE amigos_claves RENAME TO friend_keys;
ALTER TABLE friend_keys RENAME COLUMN amigo TO friend;
ALTER TABLE friend_keys RENAME COLUMN clave_cifrado TO encryption_key;
ALTER TABLE friend_keys RENAME COLUMN verificado TO verified;
ALTER TABLE friend_keys RENAME COLUMN cambio TO changed;
ALTER TABLE friend_keys RENAME COLUMN leido_hasta TO read_up_to;

ALTER TABLE amigos_alias RENAME TO friend_aliases;
ALTER TABLE friend_aliases RENAME COLUMN amigo TO friend;
ALTER TABLE friend_aliases RENAME COLUMN nota TO note;

-- Scryfall cache indexes.
DROP INDEX scryfall_nombre;
DROP INDEX scryfall_impresion;
CREATE INDEX scryfall_name ON scryfall_cards(name, lang);
CREATE INDEX scryfall_printing ON scryfall_cards(set_code, collector_number, lang);

-- Owners of the images the cleanup keeps.
UPDATE blob_refs SET owner_id = 'dice' WHERE owner_kind = 'mesa' AND owner_id = 'dados';
UPDATE blob_refs SET owner_kind = 'table' WHERE owner_kind = 'mesa';
UPDATE blob_refs SET owner_kind = 'net' WHERE owner_kind = 'red';
