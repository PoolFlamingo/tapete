-- English names for the saved settings (4.1.2). Only the keys change: the values are read in both
-- spellings. A key 4.1.2 already wrote wins over the old one.

UPDATE OR IGNORE app_settings SET key = CASE key
    WHEN 'app.icono' THEN 'app.icon'
    WHEN 'red.vuelta' THEN 'net.rejoin'
    WHEN 'red.apodo' THEN 'net.nickname'
    WHEN 'red.avatar' THEN 'net.avatar'
    WHEN 'amigos.activo' THEN 'friends.active'
    WHEN 'amigos.cursor' THEN 'friends.cursor'
    WHEN 'amigos.hola' THEN 'friends.hello'
    WHEN 'amigos.codigo' THEN 'friends.code'
    WHEN 'mesa.dados' THEN 'table.dice'
    WHEN 'mesa.tapete' THEN 'table.playmat'
    WHEN 'optimizar.descartadas' THEN 'optimize.dismissed'
    WHEN 'carpeta_importar' THEN 'import_folder'
    WHEN 'carpeta_exportar' THEN 'export_folder'
    ELSE key END;

-- The playmat of each deck and the Scryfall ids of the ghost's cards.
UPDATE OR IGNORE app_settings SET key = 'table.playmat.' || substr(key, 13)
    WHERE substr(key, 1, 12) = 'mesa.tapete.';
UPDATE OR IGNORE app_settings SET key = 'table.sparring.' || substr(key, 15)
    WHERE substr(key, 1, 14) = 'mesa.sparring.';
