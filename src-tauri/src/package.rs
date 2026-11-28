//! **Paquetes `.pbdeck`**: un deck con todas sus imágenes en un ZIP, para
//! llevárselo a otro equipo.
//!
//! - `manifest.json`: `{ format: "proxy-builder-deck", version: 2, deck,
//!   colecciones }`.
//! - `blobs/<sha256>.<ext>`: cada imagen que usa el deck (frentes, reversos,
//!   reverso por defecto y, desde la 2, arte, emblemas e imágenes de «antes»
//!   de los diseños), una vez.
//!
//! La versión 2 lleva diseños del editor de cartas y las colecciones que
//! usan; una app 1.x la rechaza (`version > VERSION`). Las letras y los packs
//! importados no viajan: en el otro equipo se usan los de la casa.
//!
//! Desde la 3.3, `biblioteca` lleva también el **linaje** del deck y la hora de
//! su versión (`store::linaje`) y la portada elegida, y un paquete se puede
//! escribir y leer **sin proxies** (`proxy_core::compartir`). Los campos son
//! opcionales: un paquete viejo se importa como un deck nuevo, y una app vieja
//! ignora los nuevos (`package::VERSION` sigue en 2).
//!
//! Un paquete puede ir **optimizado** ([`Modo::Optimizado`]): los
//! PNG sin transparencia viajan como JPEG con las mismas medidas y el manifiesto
//! apunta a sus huellas nuevas. El almacén de quien comparte no cambia. Para una
//! app vieja es un paquete normal: solo lleva JPEG en vez de PNG.
//!
//! 🛑 Al importar no se confía en nada: se rechazan las entradas con rutas
//! raras (zip-slip), cada imagen tiene que dar la huella que dice su nombre y
//! el deck nace con ids nuevos.
//!
//! 🛑 Un paquete no tiene tope de tamaño, así que **nunca se tiene entero en
//! memoria**: se lee y se escribe imagen a imagen, y lo que manda es el espacio
//! libre del disco. Si una imagen sale mal a medias, las anteriores se quedan en
//! el almacén sin que nadie las use y las recoge la limpieza (`BlobStore::gc`):
//! el deck no llega a existir.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Seek, Write};
use std::path::Path;

use proxy_core::design::model::Collection;
use proxy_core::imaging::compact;
use proxy_core::model::{BackSpec, Deck};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use ts_rs::TS;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::error::{AppError, AppResult, ErrorCode};
use crate::store::blobs::{is_fingerprint, BlobRecord, BlobStore};
use crate::store::db::Db;
use crate::store::{collections, decks, game_lists, lineage, tags};
use mesa::list::GameList;

pub const FORMAT: &str = "proxy-builder-deck";
pub const VERSION: u32 = 2;
/// Tope por imagen al descomprimir (una de 12.000 px en PNG cabe de sobra). Es
/// por imagen, no por paquete: frena las bombas de compresión.
const MAX_ENTRY: u64 = 512 * 1024 * 1024;
/// Tope del manifiesto: el texto de un deck, sin imágenes.
const MAX_MANIFEST: u64 = 128 * 1024 * 1024;
/// Topes de lo que dice un manifiesto: muy por encima de cualquier deck de verdad.
const MAX_CARDS: usize = 100_000;
const MAX_NAME: usize = 500;
const MAX_NOTES: usize = 1024 * 1024;
const MAX_LISTS: usize = 1_000;
const MAX_TAGS: usize = 1_000;
const MAX_COLLECTIONS: usize = 1_000;
/// La calidad JPEG de un paquete optimizado: a la medida de impresión no se
/// nota.
const OPTIMIZED_QUALITY: u8 = 92;
/// La de las imágenes de «antes» de un diseño: solo sirven para quitarlo.
const BEFORE_QUALITY: u8 = 85;
/// Lo que suele pesar por píxel cada calidad, medido con ilustraciones reales:
/// para decir cuánto pesará el paquete sin tener que comprimirlo.
const OPTIMIZED_BYTES_PER_PIXEL: f64 = 0.33;
const BEFORE_BYTES_PER_PIXEL: f64 = 0.24;
/// Cuántas imágenes se tienen en memoria a la vez, como mucho.
const MAX_BATCH: usize = 16;

/// Cómo va un deck en su paquete.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "ModoPaquete")]
pub enum Mode {
    /// Con sus imágenes tal cual.
    #[default]
    Original,
    /// Con los PNG sin transparencia en JPEG.
    #[serde(rename = "optimizado")]
    Optimized,
    /// Solo lo que se puede volver a bajar (`proxy_core::compartir`).
    #[serde(rename = "sinProxies")]
    WithoutProxies,
}

#[derive(Serialize, Deserialize)]
struct Manifest {
    format: String,
    version: u32,
    deck: Deck,
    /// Las colecciones que usan los diseños del deck.
    #[serde(default)]
    #[serde(rename = "colecciones")]
    collections: Vec<Collection>,
    /// Desde la 2.2: etiquetas (nombre y color) y notas del deck. Una app
    /// anterior lo ignora.
    #[serde(default)]
    #[serde(rename = "biblioteca")]
    library: Option<Library>,
}

#[derive(Serialize, Deserialize, Default)]
struct Library {
    #[serde(default)]
    #[serde(rename = "etiquetas")]
    tags: Vec<PackageTag>,
    #[serde(default)]
    #[serde(rename = "notas")]
    notes: String,
    /// El idioma del deck elegido a mano (desde la 2.3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "idioma")]
    language: Option<String>,
    /// El formato elegido a mano (desde la 4.2). Una app anterior lo ignora.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "clase")]
    deck_kind: Option<proxy_core::stats::DeckKind>,
    /// Las listas para jugar (mesa de juego), con los ids de copias del deck.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[serde(rename = "listas")]
    game_lists: Vec<GameList>,
    /// El linaje del deck (`store::linaje`): el mismo en todas sus copias.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "linaje")]
    lineage: Option<String>,
    /// La hora (ms) en que se cambió por última vez el contenido de esta
    /// versión, en el equipo donde se cambió.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "actualizado")]
    updated_at: Option<i64>,
    /// La carta elegida como portada (su id en el deck del paquete).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "portada")]
    cover: Option<String>,
    /// Lleva imágenes comprimidas para compartirlo: quien lo recibe no tiene
    /// las originales.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[serde(rename = "optimizado")]
    optimized: bool,
}

#[derive(Serialize, Deserialize)]
struct PackageTag {
    #[serde(rename = "nombre")]
    name: String,
    color: String,
    /// Desde la 3.2.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "icono")]
    icon: Option<String>,
}

fn invalid(reason: &str) -> AppError {
    AppError::new(ErrorCode::InvalidInput).with("motivo", reason)
}

fn from_zip(e: zip::result::ZipError) -> AppError {
    match e {
        zip::result::ZipError::Io(e) => e.into(),
        other => invalid("zip").with("detalle", other),
    }
}

/// Las huellas de todas las imágenes que usa un deck.
pub fn deck_blobs(deck: &Deck) -> BTreeSet<String> {
    let mut s = BTreeSet::new();
    if let Some(b) = &deck.default_back {
        s.insert(b.blob.clone());
    }
    for c in &deck.cards {
        if let Some(f) = &c.front {
            s.insert(f.blob.clone());
        }
        if let BackSpec::Dfc { image } | BackSpec::Custom { image } = &c.back {
            s.insert(image.blob.clone());
        }
        if let Some(d) = &c.design {
            s.extend(d.blobs().into_iter().map(str::to_string));
        }
    }
    s
}

/// Las colecciones que usan los diseños de un deck.
fn deck_collections(deck: &Deck, db: &Db) -> AppResult<Vec<Collection>> {
    let used: BTreeSet<&str> = deck
        .cards
        .iter()
        .filter_map(|c| c.design.as_ref()?.collection.as_deref())
        .collect();
    if used.is_empty() {
        return Ok(Vec::new());
    }
    Ok(collections::list(db)?
        .into_iter()
        .filter(|c| used.contains(c.id.as_str()))
        .collect())
}

/// Las imágenes del deck que merece la pena intentar comprimir, con su calidad.
/// Las de Scryfall no: llevan las esquinas transparentes.
pub(crate) fn qualities_for(
    deck: &Deck,
    blobs: &BlobStore,
    db: &Db,
) -> AppResult<BTreeMap<String, u8>> {
    let mut c: BTreeMap<String, u8> = BTreeMap::new();
    // Primero lo de «antes»: si esa imagen se usa también en otro sitio, manda
    // la calidad de ese otro.
    for d in deck.cards.iter().filter_map(|c| c.design.as_ref()) {
        if let Some(f) = &d.before.front {
            c.insert(f.blob.clone(), BEFORE_QUALITY);
        }
        if let BackSpec::Dfc { image } | BackSpec::Custom { image } = &d.before.back {
            c.insert(image.blob.clone(), BEFORE_QUALITY);
        }
    }
    let mut add = |h: &str| {
        c.insert(h.to_string(), OPTIMIZED_QUALITY);
    };
    if let Some(b) = &deck.default_back {
        add(&b.blob);
    }
    for card in &deck.cards {
        if let Some(f) = &card.front {
            add(&f.blob);
        }
        if let BackSpec::Dfc { image } | BackSpec::Custom { image } = &card.back {
            add(&image.blob);
        }
        if let Some(d) = &card.design {
            for art in d.faces.iter().filter_map(|f| f.art.as_ref()) {
                add(&art.image.blob);
            }
        }
    }
    for h in deck
        .cards
        .iter()
        .filter_map(|c| c.design.as_ref())
        .flat_map(|d| d.blobs())
    {
        c.entry(h.to_string()).or_insert(OPTIMIZED_QUALITY);
    }
    let mut eligible = BTreeMap::new();
    for (h, q) in c {
        if blobs
            .blob_record(db, &h)?
            .is_some_and(|f| f.ext == "png" && f.origin == "upload")
        {
            eligible.insert(h, q);
        }
    }
    Ok(eligible)
}

/// Cambia en todo el JSON cada huella por la nueva: así no se queda fuera
/// ninguna referencia, ni las que se añadan al modelo más adelante.
pub(crate) fn replace_fingerprints(v: &mut serde_json::Value, changes: &BTreeMap<String, String>) {
    match v {
        serde_json::Value::String(s) => {
            if let Some(fresh_card) = changes.get(s.as_str()) {
                s.clone_from(fresh_card);
            }
        }
        serde_json::Value::Array(a) => a.iter_mut().for_each(|x| replace_fingerprints(x, changes)),
        serde_json::Value::Object(o) => o
            .values_mut()
            .for_each(|x| replace_fingerprints(x, changes)),
        _ => {}
    }
}

/// Una imagen tal como va en el paquete.
struct PackagedImage {
    origin: String,
    hash: String,
    ext: String,
    bytes: Vec<u8>,
}

fn prepare_image(hash: &str, path: &Path, quality: Option<u8>) -> AppResult<PackagedImage> {
    let bytes = std::fs::read(path)?;
    if let Some(jpeg) = quality.and_then(|q| compact::png_to_jpeg(&bytes, q)) {
        return Ok(PackagedImage {
            origin: hash.to_string(),
            hash: Sha256::digest(&jpeg)
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect(),
            ext: "jpg".into(),
            bytes: jpeg,
        });
    }
    Ok(PackagedImage {
        origin: hash.to_string(),
        hash: hash.to_string(),
        ext: path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("bin")
            .to_string(),
        bytes,
    })
}

/// `avance(hechas, total)` se llama tras cada lote de imágenes; si devuelve
/// `false`, se deja de escribir (`Cancelled`).
fn write<W: Write + Seek>(
    w: W,
    deck: &Deck,
    blobs: &BlobStore,
    db: &Db,
    optimize: bool,
    advance: &dyn Fn(u32, u32) -> bool,
) -> AppResult<W> {
    let mut zip = ZipWriter::new(w);
    let cols = deck_collections(deck, db)?;
    let mut all = deck_blobs(deck);
    all.extend(
        cols.iter()
            .filter_map(|c| c.emblem.as_ref().map(|e| e.blob.clone())),
    );
    let qualities = if optimize {
        qualities_for(deck, blobs, db)?
    } else {
        BTreeMap::new()
    };
    let file_paths = all
        .iter()
        .map(|h| {
            let (path, _) = blobs
                .locate(db, h)?
                .ok_or_else(|| AppError::new(ErrorCode::NotFound).with("blob", h))?;
            Ok((h.as_str(), path))
        })
        .collect::<AppResult<Vec<_>>>()?;

    // Fecha fija: el mismo deck da el mismo fichero.
    let date = zip::DateTime::default();
    let deflate = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .last_modified_time(date);
    let stored = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Stored)
        .last_modified_time(date);

    // Las imágenes, unas pocas a la vez. El manifiesto va después: necesita
    // las huellas nuevas (se lee por su nombre, el orden da igual).
    let total = file_paths.len() as u32;
    let cancelled = || AppError::new(ErrorCode::Cancelled);
    if !advance(0, total) {
        return Err(cancelled());
    }
    let batch = rayon::current_num_threads().clamp(1, MAX_BATCH);
    let mut changes = BTreeMap::new();
    let mut written = BTreeSet::new();
    let mut made = 0u32;
    for chunk in file_paths.chunks(batch) {
        let prepared = chunk
            .par_iter()
            .map(|(h, path)| prepare_image(h, path, qualities.get(*h).copied()))
            .collect::<AppResult<Vec<_>>>()?;
        made += prepared.len() as u32;
        for img in prepared {
            // Dos PNG con los mismos píxeles dan el mismo JPEG, y un ZIP no
            // admite dos entradas con el mismo nombre.
            if written.insert(img.hash.clone()) {
                zip.start_file(format!("blobs/{}.{}", img.hash, img.ext), stored)
                    .map_err(from_zip)?;
                zip.write_all(&img.bytes)?;
            }
            if img.hash != img.origin {
                changes.insert(img.origin, img.hash);
            }
        }
        if !advance(made, total) {
            return Err(cancelled());
        }
    }

    let lineage_value = lineage::of(db, &deck.id)?;
    let library = Library {
        tags: tags::of_deck(db, &deck.id)?
            .into_iter()
            .map(|t| PackageTag {
                name: t.name,
                color: t.color,
                icon: t.icon,
            })
            .collect(),
        notes: decks::notes_of(db, &deck.id)?,
        language: decks::language_of(db, &deck.id)?,
        deck_kind: decks::kind_of(db, &deck.id)?,
        game_lists: game_lists::of_deck(db, &deck.id)?,
        lineage: Some(lineage_value.lineage),
        updated_at: Some(lineage_value.updated_at),
        cover: decks::cover_of(db, &deck.id)?,
        optimized: !changes.is_empty(),
    };
    let manifest = Manifest {
        format: FORMAT.into(),
        version: VERSION,
        deck: deck.clone(),
        collections: cols,
        library: Some(library),
    };
    let internal = |e: serde_json::Error| AppError::new(ErrorCode::Internal).with("detalle", e);
    let json = if changes.is_empty() {
        serde_json::to_vec_pretty(&manifest).map_err(internal)?
    } else {
        let mut value = serde_json::to_value(&manifest).map_err(internal)?;
        replace_fingerprints(&mut value, &changes);
        serde_json::to_vec_pretty(&value).map_err(internal)?
    };
    zip.start_file("manifest.json", deflate).map_err(from_zip)?;
    zip.write_all(&json)?;
    zip.finish().map_err(from_zip)
}

/// Escribe el paquete de un deck (de una vez: nunca queda uno a medias).
pub fn export(deck: &Deck, destination: &Path, blobs: &BlobStore, db: &Db) -> AppResult<u64> {
    export_with(deck, destination, blobs, db, Mode::Original)
}

/// Lo mismo, en cualquiera de los modos.
pub fn export_with(
    deck: &Deck,
    destination: &Path,
    blobs: &BlobStore,
    db: &Db,
    mode: Mode,
) -> AppResult<u64> {
    if let Some(dir) = destination.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let partial = destination.with_extension(format!("{}.part", uuid::Uuid::new_v4()));
    let done = export_to_file(deck, &partial, blobs, db, mode, &|_, _| true).and_then(|n| {
        std::fs::rename(&partial, destination)?;
        Ok(n)
    });
    if done.is_err() {
        let _ = std::fs::remove_file(&partial);
    }
    done
}

/// Escribe el paquete directamente en un fichero (para enviarlo: sin tenerlo
/// entero en memoria, unas pocas imágenes cada vez), avisando de cómo va. El
/// que llama lo borra después.
pub fn export_to_file(
    deck: &Deck,
    destination: &Path,
    blobs: &BlobStore,
    db: &Db,
    mode: Mode,
    advance: &dyn Fn(u32, u32) -> bool,
) -> AppResult<u64> {
    let d = for_mode(deck, mode);
    let f = std::fs::File::create(destination)?;
    let mut w = write(
        std::io::BufWriter::new(f),
        &d,
        blobs,
        db,
        mode == Mode::Optimized,
        advance,
    )?;
    w.flush()?;
    w.get_ref().sync_all()?;
    Ok(std::fs::metadata(destination)?.len())
}

fn for_mode(deck: &Deck, mode: Mode) -> Deck {
    if mode == Mode::WithoutProxies {
        proxy_core::share::without_proxies(deck)
    } else {
        deck.clone()
    }
}

/// Lo que suele pesar en JPEG una imagen, sin comprimirla.
pub(crate) fn jpeg_weight(f: &BlobRecord, quality: u8) -> u64 {
    let per_pixel = if quality == BEFORE_QUALITY {
        BEFORE_BYTES_PER_PIXEL
    } else {
        OPTIMIZED_BYTES_PER_PIXEL
    };
    let jpeg = (f64::from(f.width) * f64::from(f.height) * per_pixel) as u64;
    jpeg.min(f.bytes)
}

/// Lo que pesaría el paquete del deck en este modo, para la oferta, sin
/// construir nada: la suma de sus imágenes (ya vienen comprimidas) y, en
/// `Optimizado`, lo que suelen pesar en JPEG las que van a cambiar. Es una
/// estimación: un PNG con transparencia no cambia, pero saberlo pide leerlo.
pub fn estimated_size(deck: &Deck, blobs: &BlobStore, db: &Db, mode: Mode) -> u64 {
    let d = for_mode(deck, mode);
    let mut all = deck_blobs(&d);
    if let Ok(cols) = deck_collections(&d, db) {
        all.extend(
            cols.iter()
                .filter_map(|c| c.emblem.as_ref().map(|e| e.blob.clone())),
        );
    }
    let qualities = if mode == Mode::Optimized {
        qualities_for(&d, blobs, db).unwrap_or_default()
    } else {
        BTreeMap::new()
    };
    let mut total = 16 * 1024;
    for h in all {
        if let Ok(Some(f)) = blobs.blob_record(db, &h) {
            total += match qualities.get(&h) {
                Some(&q) => jpeg_weight(&f, q),
                None => f.bytes,
            };
        }
    }
    total
}

/// Una entrada entera en memoria, con su tope y sin pasar de lo que dice medir.
fn read_entry<R: Read + Seek>(zip: &mut ZipArchive<R>, i: usize, cap: u64) -> AppResult<Vec<u8>> {
    let mut f = zip.by_index(i).map_err(from_zip)?;
    let claimed_size = f.size();
    if claimed_size > cap {
        return Err(invalid("tamano"));
    }
    let mut v = Vec::with_capacity(claimed_size as usize);
    (&mut f).take(claimed_size + 1).read_to_end(&mut v)?;
    if v.len() as u64 > claimed_size {
        return Err(invalid("tamano"));
    }
    Ok(v)
}

/// Qué se hace con el deck del paquete en esta biblioteca.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum ImportTarget {
    /// Un deck nuevo que conserva el linaje del que vino (si traía uno).
    #[default]
    NewDeck,
    /// «Guardar los dos»: un deck nuevo y aparte (otro linaje, como un
    /// duplicado): ya no es el mismo deck que el de allí.
    KeepBoth,
    /// «Reemplazar el de aquí»: este deck (su id).
    Replace(String),
}

/// Cómo importar un paquete.
#[derive(Debug, Clone, Default)]
pub struct ImportOptions {
    /// Quedarse solo con las cartas originales (`compartir::sin_proxies`):
    /// no se guardan ni las imágenes propias ni las colecciones.
    pub only_originals: bool,
    pub destination: ImportTarget,
}

/// Importa un paquete y devuelve el deck nuevo (ya guardado).
pub fn import<R: Read + Seek>(r: R, blobs: &BlobStore, db: &Db) -> AppResult<Deck> {
    import_with(r, blobs, db, &ImportOptions::default())
}

/// Un linaje de fuera solo vale si es corto y de caracteres de un id.
fn valid_lineage(l: &str) -> bool {
    !l.is_empty()
        && l.len() <= 64
        && l.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Comprueba el manifiesto de fuera antes de hacer nada con él.
fn validate_manifest(m: &Manifest) -> AppResult<()> {
    if m.format != FORMAT {
        return Err(invalid("formato"));
    }
    if m.version > VERSION {
        return Err(AppError::new(ErrorCode::Unsupported).with("version", m.version));
    }
    let b = m.library.as_ref();
    let is_valid = m.deck.cards.len() <= MAX_CARDS
        && m.deck.name.chars().count() <= MAX_NAME
        && m.collections.len() <= MAX_COLLECTIONS
        && b.is_none_or(|b| {
            b.notes.len() <= MAX_NOTES
                && b.game_lists.len() <= MAX_LISTS
                && b.tags.len() <= MAX_TAGS
        });
    if is_valid {
        Ok(())
    } else {
        Err(invalid("manifiesto"))
    }
}

/// Un nombre de fuera, sin caracteres de control (los saltos de línea rompen la
/// biblioteca y los nombres de fichero).
fn clean_deck_name(n: &str) -> String {
    let clean: String = n.chars().filter(|c| !c.is_control()).collect();
    clean.trim().to_string()
}

/// Lo que el paquete dice de sí mismo, sin tocar la biblioteca: el manifiesto y
/// dónde está cada imagen (se leen luego, una a una).
struct ParsedPackage {
    manifest: Manifest,
    images: BTreeMap<String, usize>,
}

fn read_package<R: Read + Seek>(zip: &mut ZipArchive<R>) -> AppResult<ParsedPackage> {
    let mut manifest_index = None;
    let mut images = BTreeMap::new();
    for i in 0..zip.len() {
        let f = zip.by_index_raw(i).map_err(from_zip)?;
        // `enclosed_name` rechaza `..` y rutas absolutas.
        let name = f
            .enclosed_name()
            .and_then(|p| p.to_str().map(|s| s.replace('\\', "/")))
            .ok_or_else(|| invalid("ruta"))?;
        if name == "manifest.json" {
            manifest_index = Some(i);
        } else if let Some(rest) = name.strip_prefix("blobs/") {
            let hash = rest.split('.').next().unwrap_or_default();
            if !is_fingerprint(hash) || rest.contains('/') {
                return Err(invalid("ruta"));
            }
            images.insert(hash.to_string(), i);
        }
        // Cualquier otra entrada se ignora.
    }
    let i = manifest_index.ok_or_else(|| invalid("manifiesto"))?;
    let bytes = read_entry(zip, i, MAX_MANIFEST)?;
    let m: Manifest = serde_json::from_slice(&bytes).map_err(|_| invalid("manifiesto"))?;
    validate_manifest(&m)?;
    Ok(ParsedPackage {
        manifest: m,
        images,
    })
}

/// Importa un paquete con estas opciones y devuelve el deck guardado.
pub fn import_with<R: Read + Seek>(
    r: R,
    blobs: &BlobStore,
    db: &Db,
    op: &ImportOptions,
) -> AppResult<Deck> {
    let mut zip = ZipArchive::new(r).map_err(from_zip)?;
    let ParsedPackage {
        manifest: m,
        images,
    } = read_package(&mut zip)?;
    // El deck que se va a reemplazar tiene que existir antes de tocar nada.
    let local = match &op.destination {
        ImportTarget::Replace(id) => Some(decks::open(db, id)?),
        _ => None,
    };
    let mut deck = m.deck;
    deck.name = clean_deck_name(&deck.name);
    let mut cols = m.collections;
    if op.only_originals {
        deck = proxy_core::share::without_proxies(&deck);
        cols.clear();
        if deck.default_back.is_none() {
            deck.default_back = Some(blobs.generic_back(db)?);
        }
    }
    // Solo se guardan las imágenes que el deck usa (y los emblemas de sus
    // colecciones).
    let mut needed = deck_blobs(&deck);
    needed.extend(
        cols.iter()
            .filter_map(|c| c.emblem.as_ref().map(|e| e.blob.clone())),
    );
    let already_present = |h: &str| {
        blobs
            .locate(db, h)
            .ok()
            .flatten()
            .is_some_and(|(path, _)| path.exists())
    };
    if let Some(missing) = needed
        .iter()
        .find(|h| !images.contains_key(h.as_str()) && !already_present(h))
    {
        return Err(invalid("falta_imagen").with("blob", missing));
    }
    // Solo las que no están ya, y si caben. Lo que dice medir cada entrada es de
    // fiar: al leerla no se pasa de ahí (`leer_entrada`).
    let mut new_ones = Vec::new();
    let mut total = 0u64;
    for h in &needed {
        if let Some(&i) = images.get(h).filter(|_| !already_present(h)) {
            total = total.saturating_add(zip.by_index_raw(i).map_err(from_zip)?.size());
            new_ones.push((h, i));
        }
    }
    if !blobs.fits(total) {
        return Err(invalid("sin_espacio"));
    }
    for (h, i) in new_ones {
        let bytes = read_entry(&mut zip, i, MAX_ENTRY)?;
        let actual: String = Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        if actual != *h {
            return Err(invalid("huella").with("blob", h));
        }
        blobs.put_bytes(db, &bytes, deck_image_origin(&deck, h))?;
    }

    // Las colecciones: si ya hay una con el mismo id, se queda la de este
    // equipo.
    let existing: BTreeSet<String> = collections::list(db)?.into_iter().map(|c| c.id).collect();
    for col in cols {
        if !existing.contains(&col.id) {
            collections::save(db, &col)?;
        }
    }

    // Ids nuevos para las copias; las listas para jugar los siguen.
    let mut new_ids = std::collections::BTreeMap::new();
    for c in &mut deck.cards {
        let id = uuid::Uuid::new_v4().to_string();
        new_ids.insert(std::mem::replace(&mut c.id, id.clone()), id);
    }
    match &local {
        // Reemplazar: el id y el nombre son de este equipo.
        Some(l) => {
            deck.id = l.id.clone();
            deck.name = l.name.clone();
        }
        None => {
            deck.id = uuid::Uuid::new_v4().to_string();
            let existing = decks::list(db)?;
            if existing.iter().any(|d| d.name == deck.name) {
                deck.name = format!("{} (importado)", deck.name);
            }
        }
    }
    // Al reemplazar, lo de aquí antes de tocarlo: si algo de lo que sigue
    // falla, se vuelve a poner tal cual (cada paso pide la conexión por su
    // cuenta, así que no cabe en una sola transacción).
    let copy = match &local {
        Some(l) => Some(LocalCopy::of(db, l)?),
        None => None,
    };
    decks::save(db, &deck)?;
    let fresh = local.is_none();
    // Lo que sigue, si falla, no deja un deck a medias: el nuevo se borra y
    // el reemplazado vuelve a como estaba.
    let rest = (|| -> AppResult<()> {
        let b = m.library.unwrap_or_default();
        let remap = |ids: &[String]| -> Vec<String> {
            ids.iter().filter_map(|i| new_ids.get(i).cloned()).collect()
        };
        // El linaje.
        let own = lineage::of(db, &deck.id)?;
        let lineage_value = match (
            &op.destination,
            b.lineage.as_deref().filter(|l| valid_lineage(l)),
        ) {
            (ImportTarget::NewDeck, Some(l)) => l.to_string(),
            // El mismo deck de aquí, o uno aparte: el suyo.
            _ => own.lineage,
        };
        let timestamp = b.updated_at.unwrap_or(own.updated_at);
        lineage::set(db, &deck.id, &lineage_value, timestamp)?;
        // Las listas para jugar: las de aquí apuntaban a ids de carta que ya
        // no existen, así que se toman las del paquete.
        if !fresh {
            for l in game_lists::of_deck(db, &deck.id)? {
                game_lists::remove(db, &deck.id, &l.id)?;
            }
        }
        for l in &b.game_lists {
            // Una lista que no se puede guardar (sin nombre, hecha a mano)
            // no deja el deck a medias: se salta.
            let _ = game_lists::save(
                db,
                &deck.id,
                &GameList {
                    id: String::new(),
                    name: l.name.clone(),
                    commanders: remap(&l.commanders),
                    cards: remap(&l.cards),
                },
            );
        }
        // La portada: la que trae (con el id nuevo) o ninguna.
        let cover = b.cover.as_deref().and_then(|p| new_ids.get(p));
        tags::set_cover(db, &deck.id, cover.map(String::as_str))?;
        if !fresh {
            // Etiquetas, favorito, notas, idioma e historial son de este
            // equipo: no se tocan.
            return Ok(());
        }
        // Las etiquetas: las de este equipo con el mismo nombre, o nuevas.
        let mut ids = Vec::new();
        for e in &b.tags {
            if let Ok(t) = tags::create(db, &e.name, &e.color) {
                // La de este equipo manda; solo se le pone si no tenía.
                if t.icon.is_none() {
                    if let Some(i) = &e.icon {
                        let _ = tags::set_icon(db, &t.id, Some(i));
                    }
                }
                ids.push(t.id);
            }
        }
        tags::tag_decks(db, std::slice::from_ref(&deck.id), &ids, &[])?;
        if !b.notes.is_empty() {
            tags::set_notes(db, &deck.id, &b.notes)?;
        }
        // Un idioma que este equipo no conoce se ignora.
        if let Some(l) = b.language.as_deref() {
            let _ = tags::set_language(db, std::slice::from_ref(&deck.id), Some(l));
        }
        if let Some(k) = b.deck_kind {
            tags::set_kind(db, std::slice::from_ref(&deck.id), Some(k))?;
        }
        Ok(())
    })();
    if let Err(e) = rest {
        if fresh {
            let _ = decks::delete(db, &deck.id);
        }
        if let Some(c) = copy {
            if let Err(other) = c.restore(db) {
                tracing::error!(codigo = ?other.code, "importar: no se pudo restaurar el deck reemplazado");
            }
        }
        return Err(e);
    }
    Ok(deck)
}

/// Lo que «Reemplazar» cambia de un deck de aquí, para volver atrás.
struct LocalCopy {
    deck: Deck,
    game_lists: Vec<GameList>,
    cover: Option<String>,
    lineage: lineage::Lineage,
}

impl LocalCopy {
    fn of(db: &Db, deck: &Deck) -> AppResult<LocalCopy> {
        Ok(LocalCopy {
            deck: deck.clone(),
            game_lists: game_lists::of_deck(db, &deck.id)?,
            cover: decks::cover_of(db, &deck.id)?,
            lineage: lineage::of(db, &deck.id)?,
        })
    }

    fn restore(self, db: &Db) -> AppResult<()> {
        let id = &self.deck.id;
        decks::save(db, &self.deck)?;
        for l in game_lists::of_deck(db, id)? {
            game_lists::remove(db, id, &l.id)?;
        }
        for l in &self.game_lists {
            game_lists::save(db, id, l)?;
        }
        tags::set_cover(db, id, self.cover.as_deref())?;
        lineage::set(db, id, &self.lineage.lineage, self.lineage.updated_at)?;
        Ok(())
    }
}

/// Lo que dice un paquete de sí mismo, para enseñarlo antes de importarlo.
#[derive(Debug, Clone)]
pub struct PackageSummary {
    pub name: String,
    pub cards: u32,
    /// Lleva imágenes propias, diseños o reversos propios.
    pub proxies: bool,
    /// Lo que pesaría el paquete con solo las cartas originales (la suma de
    /// las imágenes que seguirían en él).
    pub originals_size: u64,
    pub lineage: Option<String>,
    pub updated_at: Option<i64>,
    /// Una miniatura JPEG de la portada.
    pub cover: Option<Vec<u8>>,
    /// Lleva imágenes comprimidas para compartirlo.
    pub optimized: bool,
}

/// Lee solo el manifiesto (y la imagen de la portada) de un paquete.
pub fn read_summary<R: Read + Seek>(r: R) -> AppResult<PackageSummary> {
    let mut zip = ZipArchive::new(r).map_err(from_zip)?;
    let idx = zip
        .index_for_name("manifest.json")
        .ok_or_else(|| invalid("manifiesto"))?;
    let bytes = read_entry(&mut zip, idx, MAX_MANIFEST)?;
    let m: Manifest = serde_json::from_slice(&bytes).map_err(|_| invalid("manifiesto"))?;
    validate_manifest(&m)?;
    let b = m.library.unwrap_or_default();
    // La portada: la elegida o la primera carta con imagen.
    let card = b
        .cover
        .as_deref()
        .and_then(|p| m.deck.cards.iter().find(|c| c.id == p && c.front.is_some()))
        .or_else(|| m.deck.cards.iter().find(|c| c.front.is_some()));
    let mut cover = None;
    if let Some(f) = card.and_then(|c| c.front.as_ref()) {
        if is_fingerprint(&f.blob) {
            let prefix = format!("blobs/{}.", f.blob);
            let idx = (0..zip.len())
                .find(|&i| matches!(zip.name_for_index(i), Some(Ok(n)) if n.starts_with(&prefix)));
            if let Some(i) = idx {
                if let Ok(img) = read_entry(&mut zip, i, MAX_ENTRY) {
                    cover = thumbnail(&img);
                }
            }
        }
    }
    // Lo que quedaría sin proxies: las imágenes que sigue usando el deck.
    let remaining = deck_blobs(&proxy_core::share::without_proxies(&m.deck));
    let mut originals_size = 16 * 1024u64;
    for i in 0..zip.len() {
        let Some(Ok(n)) = zip.name_for_index(i) else {
            continue;
        };
        let hash = n
            .strip_prefix("blobs/")
            .and_then(|r| r.split('.').next())
            .unwrap_or_default()
            .to_string();
        if remaining.contains(&hash) {
            if let Ok(f) = zip.by_index_raw(i) {
                originals_size += f.compressed_size();
            }
        }
    }
    Ok(PackageSummary {
        name: clean_deck_name(&m.deck.name),
        cards: m.deck.cards.len() as u32,
        proxies: proxy_core::share::proxy_summary(&m.deck).has(),
        originals_size,
        lineage: b.lineage.filter(|l| valid_lineage(l)),
        updated_at: b.updated_at,
        cover,
        optimized: b.optimized,
    })
}

/// Una miniatura JPEG pequeña (36 px de ancho) de una imagen de carta.
pub fn thumbnail(bytes: &[u8]) -> Option<Vec<u8>> {
    let img = proxy_core::imaging::decode::decode(bytes).ok()?;
    let (w, h) = (img.width().max(1), img.height().max(1));
    let width = 36u32;
    let height = (u64::from(h) * u64::from(width) / u64::from(w)).clamp(1, 80) as u32;
    let small = image::imageops::thumbnail(&img, width, height);
    proxy_core::imaging::encode::jpeg(&small, 55).ok()
}

/// El origen con el que entró la imagen en el equipo de origen (lo dice el deck).
fn deck_image_origin(deck: &Deck, hash: &str) -> proxy_core::model::ImageOrigin {
    let all = deck
        .default_back
        .iter()
        .chain(deck.cards.iter().filter_map(|c| c.front.as_ref()))
        .chain(deck.cards.iter().filter_map(|c| match &c.back {
            BackSpec::Dfc { image } | BackSpec::Custom { image } => Some(image),
            BackSpec::DeckDefault => None,
        }));
    for img in all {
        if img.blob == hash {
            return img.origin;
        }
    }
    proxy_core::model::ImageOrigin::Upload
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::blobs::tests::png;
    use proxy_core::model::*;

    fn environment() -> (tempfile::TempDir, Db, BlobStore) {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::in_memory().unwrap();
        let s = BlobStore::new(dir.path().join("blobs"));
        (dir, db, s)
    }

    fn deck_with_images(db: &Db, s: &BlobStore) -> Deck {
        let a = s
            .put_bytes(db, &png(20, 28, 1), ImageOrigin::Upload)
            .unwrap();
        let b = s
            .put_bytes(db, &png(20, 28, 2), ImageOrigin::Upload)
            .unwrap();
        let mut d = decks::create(db, "Mi deck", Some(b.clone())).unwrap();
        d.cards.push(DeckCard {
            id: "c1".into(),
            source: CardSource::Custom {
                scryfall_id: None,
                external: None,
            },
            front: Some(a),
            back: BackSpec::DeckDefault,
            edits: CardEdits::default(),
            locked: false,
            meta: CardMeta::default(),
            design: None,
            mark: None,
        });
        decks::save(db, &d).unwrap();
        d
    }

    fn named_entry<R: Read + Seek>(zip: &mut ZipArchive<R>, i: usize) -> (String, Vec<u8>) {
        let name = zip.by_index_raw(i).unwrap().name().unwrap().to_string();
        (name, read_entry(zip, i, MAX_ENTRY).unwrap())
    }

    /// Azar repetible (xorshift): la semilla que falle se puede volver a probar.
    struct Rng(u64);

    impl Rng {
        fn new(seed: u64) -> Rng {
            Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
        }
        fn n(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
        fn below(&mut self, m: usize) -> usize {
            (self.n() % m.max(1) as u64) as usize
        }
    }

    /// Cuántas vueltas: pocas en el CI, las que se quiera a mano con `PB_ITERACIONES`.
    fn iterations(factory_default: u64) -> u64 {
        std::env::var("PB_ITERACIONES")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(factory_default)
    }

    /// Unos bytes con cambios al azar: voltear, cortar, meter o pisar con lo que
    /// más rompe.
    fn corrupt(rng: &mut Rng, bytes: &[u8]) -> Vec<u8> {
        let mut b = bytes.to_vec();
        for _ in 0..1 + rng.below(8) {
            if b.is_empty() {
                break;
            }
            let i = rng.below(b.len());
            match rng.below(5) {
                0 => b[i] ^= 1 << rng.below(8),
                1 => b[i] = [0u8, 0xff, 0x7f, 0x80][rng.below(4)],
                2 => b.truncate(i),
                3 => b.insert(i, rng.n() as u8),
                _ => {
                    let f = (i + 8).min(b.len());
                    b[i..f].fill(0xff);
                }
            }
        }
        b
    }

    /// Cambia un valor cualquiera del JSON por algo raro.
    fn corrupt_json(rng: &mut Rng, v: &mut serde_json::Value) {
        use serde_json::{json, Value};
        let weird = |rng: &mut Rng| -> Value {
            match rng.below(9) {
                0 => Value::Null,
                1 => json!(-1),
                2 => json!(u64::MAX),
                3 => json!("../../../etc/passwd"),
                4 => json!("a\u{0}\n\u{1b}[31m<script>"),
                5 => json!("x".repeat(70_000)),
                6 => json!([]),
                7 => json!({}),
                _ => json!(true),
            }
        };
        match v {
            Value::Object(o) if !o.is_empty() => {
                let i = rng.below(o.len());
                if let Some(x) = o.values_mut().nth(i) {
                    if rng.below(3) == 0 {
                        *x = weird(rng);
                    } else {
                        corrupt_json(rng, x);
                    }
                }
            }
            Value::Array(a) if !a.is_empty() => {
                let i = rng.below(a.len());
                if rng.below(3) == 0 {
                    a[i] = weird(rng);
                } else {
                    corrupt_json(rng, &mut a[i]);
                }
            }
            other => *other = weird(rng),
        }
    }

    /// Lo que se le pide a un paquete hostil: que nunca reviente, y que lo que entre
    /// sea un deck entero, con todas sus imágenes.
    fn check_import(seed: u64, downloaded: Vec<u8>, s: &BlobStore, db: &Db) -> bool {
        let before = decks::list(db).unwrap().len();
        let _ = read_summary(std::io::Cursor::new(&downloaded));
        match import(std::io::Cursor::new(&downloaded), s, db) {
            Ok(d) => {
                for h in deck_blobs(&d) {
                    assert!(
                        s.locate(db, &h).unwrap().is_some(),
                        "semilla {seed}: entró un deck sin su imagen {h}"
                    );
                }
                assert!(decks::open(db, &d.id).is_ok(), "semilla {seed}");
                decks::delete(db, &d.id).unwrap();
                true
            }
            Err(_) => {
                assert_eq!(
                    decks::list(db).unwrap().len(),
                    before,
                    "semilla {seed}: un error dejó un deck a medias"
                );
                false
            }
        }
    }

    #[test]
    fn a_randomly_corrupted_package_never_crashes_or_half_imports() {
        let (dir, db, s) = environment();
        let d = deck_with_images(&db, &s);
        let path = dir.path().join("x.pbdeck");
        export(&d, &path, &s, &db).unwrap();
        let good = std::fs::read(&path).unwrap();
        let (_d2, db2, s2) = environment();
        let iterations = iterations(300);
        let mut accepted = 0u64;
        for seed in 1..=iterations {
            let mut rng = Rng::new(seed);
            accepted += u64::from(check_import(seed, corrupt(&mut rng, &good), &s2, &db2));
        }
        eprintln!("bytes estropeados: entran {accepted} de {iterations}");
    }

    #[test]
    fn a_randomly_corrupted_manifest_never_crashes_or_half_imports() {
        let (dir, db, s) = environment();
        let d = deck_with_images(&db, &s);
        let path = dir.path().join("x.pbdeck");
        export(&d, &path, &s, &db).unwrap();
        let (_d2, db2, s2) = environment();
        let iterations = iterations(300);
        let mut accepted = 0u64;
        for seed in 1..=iterations {
            let mut rng = Rng::new(seed);
            let downloaded = rewrite_manifest(&path, |v| corrupt_json(&mut rng, v));
            accepted += u64::from(check_import(seed, downloaded, &s2, &db2));
        }
        eprintln!("manifiestos estropeados: entran {accepted} de {iterations}");
        // Si no entrara ninguno, o entraran todos, esto no estaría probando nada.
        assert!(
            accepted > 0 && accepted < iterations,
            "entran {accepted} de {iterations}"
        );
    }

    #[test]
    fn a_randomly_corrupted_image_does_not_crash_decoder() {
        let good_image = png(40, 56, 3);
        let jpeg = proxy_core::imaging::encode::jpeg(
            &proxy_core::imaging::decode::decode(&good_image).unwrap(),
            80,
        )
        .unwrap();
        for seed in 1..=iterations(300) {
            let mut rng = Rng::new(seed);
            let _ = thumbnail(&corrupt(&mut rng, &good_image));
            let _ = thumbnail(&corrupt(&mut rng, &jpeg));
        }
    }

    #[test]
    fn an_unreasonably_large_manifest_is_rejected() {
        let (dir, db, s) = environment();
        let d = deck_with_images(&db, &s);
        let path = dir.path().join("x.pbdeck");
        export(&d, &path, &s, &db).unwrap();
        for remap in [
            (|v: &mut serde_json::Value| {
                v["deck"]["name"] = "x".repeat(MAX_NAME + 1).into();
            }) as fn(&mut serde_json::Value),
            |v| v["biblioteca"]["notas"] = "x".repeat(MAX_NOTES + 1).into(),
            |v| {
                let card = v["deck"]["cards"][0].clone();
                v["deck"]["cards"] = vec![card; MAX_CARDS + 1].into();
            },
        ] {
            let p = rewrite_manifest(&path, remap);
            let (_d2, db2, s2) = environment();
            let e = import(std::io::Cursor::new(p), &s2, &db2).unwrap_err();
            assert_eq!(e.params["motivo"], "manifiesto");
        }
        // Un nombre con saltos de línea entra limpio.
        let p = rewrite_manifest(&path, |v| v["deck"]["name"] = " a\nb\u{1b} ".into());
        let (_d2, db2, s2) = environment();
        let n = import(std::io::Cursor::new(p), &s2, &db2).unwrap();
        assert_eq!(n.name, "ab");
    }

    /// Una imagen de verdad con una cola de relleno: pesa lo que se quiera.
    fn image_with_padding(i: u32, mb: usize) -> Vec<u8> {
        let mut bytes = png(20, 28, 9);
        let start = bytes.len();
        bytes.resize(start + mb * 1024 * 1024, 0);
        let mut x = u64::from(i).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        for b in bytes[start..].chunks_mut(8) {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            b.copy_from_slice(&x.to_le_bytes()[..b.len()]);
        }
        bytes
    }

    /// Un ZIP pasa de 4 GiB (ZIP64): se escribe, se lee y no se tiene en memoria. A
    /// mano: `cargo test --lib -- --ignored --nocapture de_mas_de_4_gb`.
    #[test]
    #[ignore]
    fn a_package_over_4gb_round_trips() {
        let (dir, db, s) = environment();
        let mut d = decks::create(&db, "Enorme", None).unwrap();
        let n = 46;
        for i in 0..n {
            let img = s
                .put_bytes(&db, &image_with_padding(i, 100), ImageOrigin::Upload)
                .unwrap();
            d.cards.push(DeckCard {
                id: format!("c{i}"),
                source: CardSource::Blank,
                front: Some(img),
                back: BackSpec::DeckDefault,
                edits: CardEdits::default(),
                locked: false,
                meta: CardMeta::default(),
                design: None,
                mark: None,
            });
        }
        decks::save(&db, &d).unwrap();
        let path = dir.path().join("x.pbdeck");
        let bytes = export(&d, &path, &s, &db).unwrap();
        assert!(bytes > 4 * 1024 * 1024 * 1024, "{bytes}");
        let (_dir2, db2, s2) = environment();
        let fresh = import(
            std::io::BufReader::new(std::fs::File::open(&path).unwrap()),
            &s2,
            &db2,
        )
        .unwrap();
        assert_eq!(fresh.cards.len(), n as usize);
        for c in &fresh.cards {
            assert!(s2
                .locate(&db2, &c.front.as_ref().unwrap().blob)
                .unwrap()
                .is_some());
        }
    }

    /// Un manifiesto de más del tope (una bomba de compresión) ni se intenta leer.
    #[test]
    fn a_huge_manifest_is_not_read() {
        let dir = tempfile::tempdir().unwrap();
        let huge = dir.path().join("enorme.pbdeck");
        {
            let f = std::fs::File::create(&huge).unwrap();
            let mut z = ZipWriter::new(f);
            z.start_file(
                "manifest.json",
                SimpleFileOptions::default().compression_method(CompressionMethod::Deflated),
            )
            .unwrap();
            let block = vec![b' '; 1024 * 1024];
            for _ in 0..(MAX_MANIFEST / (1024 * 1024) + 1) {
                z.write_all(&block).unwrap();
            }
            z.finish().unwrap();
        }
        let (_d2, db2, s2) = environment();
        let e = import(std::fs::File::open(&huge).unwrap(), &s2, &db2).unwrap_err();
        assert_eq!(e.params["motivo"], "tamano");
    }

    #[test]
    fn game_lists_travel_with_new_ids() {
        let (dir, db, s) = environment();
        let d = deck_with_images(&db, &s);
        game_lists::save(
            &db,
            &d.id,
            &GameList {
                id: String::new(),
                name: "Torneo".into(),
                commanders: vec!["c1".into()],
                cards: vec!["c1".into(), "ya-no-esta".into()],
            },
        )
        .unwrap();
        let path = dir.path().join("x.pbdeck");
        export(&d, &path, &s, &db).unwrap();
        let (_dir2, db2, s2) = environment();
        let fresh = import(std::fs::File::open(&path).unwrap(), &s2, &db2).unwrap();
        let l = game_lists::of_deck(&db2, &fresh.id).unwrap();
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].name, "Torneo");
        let id = fresh.cards[0].id.clone();
        assert_ne!(id, "c1");
        assert_eq!(l[0].commanders, vec![id.clone()]);
        assert_eq!(l[0].cards, vec![id], "la que no estaba en el deck, fuera");
    }

    #[test]
    fn tags_and_notes_travel() {
        let (dir, db, s) = environment();
        let d = deck_with_images(&db, &s);
        let t = tags::create(&db, "Torneo", "red").unwrap();
        tags::tag_decks(&db, std::slice::from_ref(&d.id), &[t.id], &[]).unwrap();
        tags::set_notes(&db, &d.id, "Mazo del viernes").unwrap();
        tags::set_language(&db, std::slice::from_ref(&d.id), Some("es")).unwrap();
        tags::set_kind(
            &db,
            std::slice::from_ref(&d.id),
            Some(proxy_core::stats::DeckKind::Commander),
        )
        .unwrap();
        let path = dir.path().join("x.pbdeck");
        export(&d, &path, &s, &db).unwrap();

        // En el otro equipo ya hay una «torneo» (azul): se usa esa.
        let (_dir2, db2, s2) = environment();
        let existing = tags::create(&db2, "torneo", "blue").unwrap();
        let fresh = import(std::fs::File::open(&path).unwrap(), &s2, &db2).unwrap();
        let r = decks::list(&db2).unwrap();
        let r = r.iter().find(|x| x.id == fresh.id).unwrap();
        assert_eq!(r.tags, vec![existing.id]);
        assert_eq!(r.notes, "Mazo del viernes");
        assert_eq!(r.lang_override.as_deref(), Some("es"));
        assert_eq!(
            r.kind_override,
            Some(proxy_core::stats::DeckKind::Commander)
        );
        assert_eq!(tags::list(&db2).unwrap().len(), 1);
    }

    #[test]
    fn round_trip_on_a_clean_machine() {
        let (dir, db, s) = environment();
        let d = deck_with_images(&db, &s);
        let path = dir.path().join("x.pbdeck");
        export(&d, &path, &s, &db).unwrap();

        let (_dir2, db2, s2) = environment();
        let fresh = import(std::fs::File::open(&path).unwrap(), &s2, &db2).unwrap();
        assert_ne!(fresh.id, d.id);
        assert_eq!(fresh.name, "Mi deck");
        assert_eq!(fresh.cards.len(), 1);
        assert_ne!(fresh.cards[0].id, "c1");
        assert_eq!(deck_blobs(&fresh), deck_blobs(&d));
        for h in deck_blobs(&fresh) {
            assert!(s2.locate(&db2, &h).unwrap().is_some());
        }
        // Importar otra vez en el mismo sitio le cambia el nombre.
        let other = import(std::fs::File::open(&path).unwrap(), &s2, &db2).unwrap();
        assert_eq!(other.name, "Mi deck (importado)");
    }

    #[test]
    fn a_designed_deck_travels_with_art_and_collection() {
        use proxy_core::design::model::*;
        let (dir, db, s) = environment();
        let mut d = deck_with_images(&db, &s);
        let art = s
            .put_bytes(&db, &png(30, 20, 7), ImageOrigin::Upload)
            .unwrap();
        let slime = s
            .put_bytes(&db, &png(8, 6, 8), ImageOrigin::Upload)
            .unwrap();
        let mut col = collections::tests::new_collection("Tensura 2");
        col.emblem = Some(slime.clone());
        let col = collections::save(&db, &col).unwrap();
        let c = d.cards[0].clone();
        let data = CardData {
            scryfall_id: "x".into(),
            layout: "normal".into(),
            faces: vec![FaceData::default()],
            ..CardData::default()
        };
        let mut design = crate::design::draft::assemble_draft(&c, data, Some(&col), &[]).design;
        design.faces[0].art = Some(ArtRef {
            image: art.clone(),
            source: ArtSource::Upload,
            framing: ArtFraming::default(),
        });
        d.cards[0].design = Some(design);
        decks::save(&db, &d).unwrap();
        let path = dir.path().join("x.pbdeck");
        export(&d, &path, &s, &db).unwrap();

        let (_dir2, db2, s2) = environment();
        let fresh = import(std::fs::File::open(&path).unwrap(), &s2, &db2).unwrap();
        assert!(fresh.cards[0].design.is_some());
        assert!(s2.locate(&db2, &art.blob).unwrap().is_some());
        assert!(s2.locate(&db2, &slime.blob).unwrap().is_some());
        let cols = collections::list(&db2).unwrap();
        assert_eq!(cols.len(), 1);
        assert_eq!(cols[0].id, col.id);
        // El arte queda protegido de la limpieza en el equipo nuevo.
        db2.conn()
            .unwrap()
            .execute("UPDATE blobs SET created_at = 0", [])
            .unwrap();
        s2.gc(&db2, false).unwrap();
        assert!(s2.locate(&db2, &art.blob).unwrap().is_some());
        assert!(s2.locate(&db2, &slime.blob).unwrap().is_some());
    }

    #[test]
    fn same_deck_gives_same_file() {
        let (dir, db, s) = environment();
        let d = deck_with_images(&db, &s);
        let (a, b) = (dir.path().join("a.pbdeck"), dir.path().join("b.pbdeck"));
        export(&d, &a, &s, &db).unwrap();
        export(&d, &b, &s, &db).unwrap();
        assert_eq!(std::fs::read(a).unwrap(), std::fs::read(b).unwrap());
    }

    fn handmade_zip(entries: &[(&str, Vec<u8>)]) -> Vec<u8> {
        let mut z = ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (n, b) in entries {
            z.start_file(*n, SimpleFileOptions::default()).unwrap();
            z.write_all(b).unwrap();
        }
        z.finish().unwrap().into_inner()
    }

    #[test]
    fn a_tampered_image_is_rejected() {
        let (dir, db, s) = environment();
        let d = deck_with_images(&db, &s);
        let path = dir.path().join("x.pbdeck");
        export(&d, &path, &s, &db).unwrap();
        let mut zip = ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let mut entries = Vec::new();
        for i in 0..zip.len() {
            let (n, mut b) = named_entry(&mut zip, i);
            if n.starts_with("blobs/") {
                let last = b.len() - 1;
                b[last] ^= 0xff;
            }
            entries.push((n, b));
        }
        let refs: Vec<(&str, Vec<u8>)> = entries
            .iter()
            .map(|(n, b)| (n.as_str(), b.clone()))
            .collect();
        let (_d2, db2, s2) = environment();
        let e = import(std::io::Cursor::new(handmade_zip(&refs)), &s2, &db2).unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidInput);
    }

    #[test]
    fn a_dotted_path_is_rejected() {
        let (_d, db, s) = environment();
        let z = handmade_zip(&[("../fuera.txt", b"x".to_vec())]);
        assert!(import(std::io::Cursor::new(z), &s, &db).is_err());
        let z = handmade_zip(&[("/etc/passwd", b"x".to_vec())]);
        assert!(import(std::io::Cursor::new(z), &s, &db).is_err());
    }

    fn import_from(path: &Path, s: &BlobStore, db: &Db, op: &ImportOptions) -> Deck {
        import_with(std::fs::File::open(path).unwrap(), s, db, op).unwrap()
    }

    #[test]
    fn lineage_round_trips_between_machines() {
        let (dir, db, s) = environment();
        let d = deck_with_images(&db, &s);
        let origin_value = lineage::of(&db, &d.id).unwrap();
        assert_eq!(origin_value.lineage, d.id);
        let a = dir.path().join("a.pbdeck");
        export(&d, &a, &s, &db).unwrap();

        // En el segundo equipo conserva el linaje y la hora de la versión.
        let (dir2, db2, s2) = environment();
        let on_second = import_from(&a, &s2, &db2, &ImportOptions::default());
        assert_ne!(on_second.id, d.id);
        let l2 = lineage::of(&db2, &on_second.id).unwrap();
        assert_eq!(l2, origin_value);

        // De vuelta al primero, sigue siendo el mismo.
        let b = dir2.path().join("b.pbdeck");
        export(&on_second, &b, &s2, &db2).unwrap();
        let returned = import_from(&b, &s, &db, &ImportOptions::default());
        assert_eq!(lineage::of(&db, &returned.id).unwrap().lineage, d.id);
        assert_eq!(lineage::decks_of(&db, &d.id).unwrap().len(), 2);
    }

    #[test]
    fn keep_both_and_duplicate_get_new_lineage() {
        let (dir, db, s) = environment();
        let d = deck_with_images(&db, &s);
        let path = dir.path().join("a.pbdeck");
        export(&d, &path, &s, &db).unwrap();
        let separate = import_from(
            &path,
            &s,
            &db,
            &ImportOptions {
                destination: ImportTarget::KeepBoth,
                ..ImportOptions::default()
            },
        );
        assert_eq!(separate.name, "Mi deck (importado)");
        assert_eq!(lineage::of(&db, &separate.id).unwrap().lineage, separate.id);
        let copy = decks::duplicate(&db, &d.id, "copia").unwrap();
        assert_eq!(lineage::of(&db, &copy.id).unwrap().lineage, copy.id);
        assert_eq!(lineage::decks_of(&db, &d.id).unwrap().len(), 1);
    }

    /// Reescribe el manifiesto de un paquete (para imitar los de antes).
    fn rewrite_manifest(path: &Path, f: impl FnOnce(&mut serde_json::Value)) -> Vec<u8> {
        let mut zip = ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
        let mut entries = Vec::new();
        for i in 0..zip.len() {
            let (n, b) = named_entry(&mut zip, i);
            entries.push((n, b));
        }
        let mut f = Some(f);
        let refs: Vec<(String, Vec<u8>)> = entries
            .into_iter()
            .map(|(n, b)| {
                if n == "manifest.json" {
                    let mut v: serde_json::Value = serde_json::from_slice(&b).unwrap();
                    (f.take().unwrap())(&mut v);
                    (n, serde_json::to_vec(&v).unwrap())
                } else {
                    (n, b)
                }
            })
            .collect();
        let refs: Vec<(&str, Vec<u8>)> =
            refs.iter().map(|(n, b)| (n.as_str(), b.clone())).collect();
        handmade_zip(&refs)
    }

    #[test]
    fn old_packages_still_import_as_new_decks() {
        let (dir, db, s) = environment();
        let d = deck_with_images(&db, &s);
        let t = tags::create(&db, "Torneo", "red").unwrap();
        tags::tag_decks(&db, std::slice::from_ref(&d.id), &[t.id], &[]).unwrap();
        game_lists::save(
            &db,
            &d.id,
            &GameList {
                id: String::new(),
                name: "L".into(),
                commanders: vec!["c1".into()],
                cards: vec!["c1".into()],
            },
        )
        .unwrap();
        let path = dir.path().join("a.pbdeck");
        export(&d, &path, &s, &db).unwrap();

        // La 3.2.3: la biblioteca sin linaje, hora ni portada.
        let v3 = rewrite_manifest(&path, |m| {
            let b = m["biblioteca"].as_object_mut().unwrap();
            b.remove("linaje");
            b.remove("actualizado");
            b.remove("portada");
        });
        // La 2.7.2: ni listas ni iconos (ni la `biblioteca` de antes de la 2.2).
        let v2 = rewrite_manifest(&path, |m| {
            m.as_object_mut().unwrap().remove("biblioteca");
        });
        for (name, bytes) in [("3.2.3", v3), ("2.7.2", v2)] {
            let (_d2, db2, s2) = environment();
            let fresh = import(std::io::Cursor::new(bytes), &s2, &db2).unwrap_or_else(|e| {
                panic!("el paquete de la {name} no se importa: {e:?}");
            });
            assert_eq!(fresh.cards.len(), 1, "{name}");
            // Sin linaje: cuenta como un deck nuevo (el suyo propio).
            assert_eq!(
                lineage::of(&db2, &fresh.id).unwrap().lineage,
                fresh.id,
                "{name}"
            );
        }
    }

    #[test]
    fn a_weird_foreign_lineage_is_ignored() {
        let (dir, db, s) = environment();
        let d = deck_with_images(&db, &s);
        let path = dir.path().join("a.pbdeck");
        export(&d, &path, &s, &db).unwrap();
        let bad = rewrite_manifest(&path, |m| {
            m["biblioteca"]["linaje"] = serde_json::json!("x'; DROP TABLE decks; --");
        });
        let (_d2, db2, s2) = environment();
        let n = import(std::io::Cursor::new(bad), &s2, &db2).unwrap();
        assert_eq!(lineage::of(&db2, &n.id).unwrap().lineage, n.id);
    }

    #[test]
    fn replace_keeps_local_data_and_takes_cards_lists_and_cover() {
        // El equipo de origen: un deck con dos cartas, una lista y portada.
        let (dir, db, s) = environment();
        let mut d = deck_with_images(&db, &s);
        let extra = s
            .put_bytes(&db, &png(20, 28, 9), ImageOrigin::Upload)
            .unwrap();
        d.cards.push(DeckCard {
            id: "c2".into(),
            front: Some(extra),
            ..d.cards[0].clone()
        });
        decks::save(&db, &d).unwrap();
        game_lists::save(
            &db,
            &d.id,
            &GameList {
                id: String::new(),
                name: "Nueva".into(),
                commanders: vec!["c2".into()],
                cards: vec!["c1".into(), "c2".into()],
            },
        )
        .unwrap();
        tags::set_cover(&db, &d.id, Some("c2")).unwrap();
        let path = dir.path().join("a.pbdeck");
        export(&d, &path, &s, &db).unwrap();

        // Este equipo: el mismo deck (primera versión), con lo suyo.
        let (_dir2, db2, s2) = environment();
        let first_one = {
            let mut old_one = d.clone();
            old_one.cards.truncate(1);
            let r = dir.path().join("vieja.pbdeck");
            // La primera versión viaja primero.
            let (_d, dbv, sv) = environment();
            for c in &old_one.cards {
                let f = c.front.as_ref().unwrap();
                let (image_path, _) = s.locate(&db, &f.blob).unwrap().unwrap();
                sv.put_bytes(
                    &dbv,
                    &std::fs::read(image_path).unwrap(),
                    ImageOrigin::Upload,
                )
                .unwrap();
            }
            if let Some(b) = &old_one.default_back {
                let (image_path, _) = s.locate(&db, &b.blob).unwrap().unwrap();
                sv.put_bytes(
                    &dbv,
                    &std::fs::read(image_path).unwrap(),
                    ImageOrigin::Upload,
                )
                .unwrap();
            }
            decks::save(&dbv, &old_one).unwrap();
            lineage::set(&dbv, &old_one.id, &d.id, 1).unwrap();
            export(&old_one, &r, &sv, &dbv).unwrap();
            import_from(&r, &s2, &db2, &ImportOptions::default())
        };
        let t = tags::create(&db2, "Mía", "blue").unwrap();
        tags::tag_decks(
            &db2,
            std::slice::from_ref(&first_one.id),
            std::slice::from_ref(&t.id),
            &[],
        )
        .unwrap();
        tags::set_notes(&db2, &first_one.id, "mis notas").unwrap();
        tags::set_pinned(&db2, std::slice::from_ref(&first_one.id), true).unwrap();
        tags::set_language(&db2, std::slice::from_ref(&first_one.id), Some("fr")).unwrap();
        decks::rename(&db2, &first_one.id, "Mi nombre").unwrap();
        game_lists::save(
            &db2,
            &first_one.id,
            &GameList {
                id: String::new(),
                name: "Vieja".into(),
                commanders: vec![first_one.cards[0].id.clone()],
                cards: vec![first_one.cards[0].id.clone()],
            },
        )
        .unwrap();
        // Una partida del historial apunta al deck.
        db2.conn()
            .unwrap()
            .execute_batch(&format!(
                "INSERT INTO partidas (id, empezada, terminada, formato, modo, jugadores, ganadores, como, rondas, duracion_ms, version_catalogo)
                   VALUES ('p1', 1, 2, '\"commander\"', '\"solitario\"', '[]', '[]', 'x', 1, 1, 1);
                 INSERT INTO partida_decks (partida_id, jugador, deck_id, puesto) VALUES ('p1', 0, '{}', 1);",
                first_one.id
            ))
            .unwrap();

        // Reemplazar.
        let done = import_from(
            &path,
            &s2,
            &db2,
            &ImportOptions {
                destination: ImportTarget::Replace(first_one.id.clone()),
                ..ImportOptions::default()
            },
        );
        assert_eq!(done.id, first_one.id, "conserva el id");
        let now = decks::open(&db2, &first_one.id).unwrap();
        assert_eq!(now.cards.len(), 2, "toma las cartas");
        assert_eq!(now.name, "Mi nombre", "conserva el nombre de aquí");
        let r = decks::list(&db2).unwrap();
        let r = r.iter().find(|x| x.id == first_one.id).unwrap();
        assert_eq!(r.tags, vec![t.id], "conserva las etiquetas");
        assert_eq!(r.notes, "mis notas");
        assert!(r.pinned);
        assert_eq!(r.lang_override.as_deref(), Some("fr"));
        // Las listas son las del paquete, con los ids nuevos.
        let l = game_lists::of_deck(&db2, &first_one.id).unwrap();
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].name, "Nueva");
        assert_eq!(l[0].commanders, vec![now.cards[1].id.clone()]);
        // La portada: la del paquete, con el id nuevo.
        assert_eq!(r.cover_card_id.as_deref(), Some(now.cards[1].id.as_str()));
        // Sigue habiendo un solo deck y su linaje.
        assert_eq!(decks::list(&db2).unwrap().len(), 1);
        assert_eq!(lineage::of(&db2, &first_one.id).unwrap().lineage, d.id);
        // Y el historial sigue colgando del mismo id.
        let n: i64 = db2
            .conn()
            .unwrap()
            .query_row(
                "SELECT COUNT(*) FROM partida_decks WHERE deck_id = ?1",
                [&first_one.id],
                |r| r.get(0),
            )
            .unwrap_or(1);
        assert_eq!(n, 1);
    }

    #[test]
    fn a_failed_replace_restores_the_local_deck() {
        let (dir, db, s) = environment();
        let d = deck_with_images(&db, &s);
        game_lists::save(
            &db,
            &d.id,
            &GameList {
                id: "l1".into(),
                name: "Mía".into(),
                commanders: vec!["c1".into()],
                cards: vec!["c1".into()],
            },
        )
        .unwrap();
        tags::set_cover(&db, &d.id, Some("c1")).unwrap();
        let before = lineage::of(&db, &d.id).unwrap();
        let path = dir.path().join("a.pbdeck");
        export(&d, &path, &s, &db).unwrap();
        // Un paquete con una hora que la base rechaza al poner el linaje
        // (después de guardar las cartas nuevas).
        let bytes = rewrite_manifest(&path, |v| {
            v["biblioteca"]["actualizado"] = serde_json::json!(4242);
        });
        db.conn()
            .unwrap()
            .execute_batch(
                "CREATE TRIGGER rompe BEFORE UPDATE OF linaje ON deck_linaje
                 WHEN NEW.actualizado = 4242 BEGIN SELECT RAISE(ABORT, 'rompe'); END;",
            )
            .unwrap();
        let e = import_with(
            std::io::Cursor::new(bytes),
            &s,
            &db,
            &ImportOptions {
                destination: ImportTarget::Replace(d.id.clone()),
                ..ImportOptions::default()
            },
        );
        assert!(e.is_err());
        let now = decks::open(&db, &d.id).unwrap();
        assert_eq!(
            now.cards.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
            vec!["c1"],
            "las cartas de antes, con sus ids"
        );
        let l = game_lists::of_deck(&db, &d.id).unwrap();
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].id, "l1");
        assert_eq!(decks::cover_of(&db, &d.id).unwrap().as_deref(), Some("c1"));
        assert_eq!(lineage::of(&db, &d.id).unwrap(), before);
        assert_eq!(decks::list(&db).unwrap().len(), 1);
    }

    #[test]
    fn replacing_a_missing_deck_does_nothing() {
        let (dir, db, s) = environment();
        let d = deck_with_images(&db, &s);
        let path = dir.path().join("a.pbdeck");
        export(&d, &path, &s, &db).unwrap();
        let (_d2, db2, s2) = environment();
        let e = import_with(
            std::fs::File::open(&path).unwrap(),
            &s2,
            &db2,
            &ImportOptions {
                destination: ImportTarget::Replace("no-existe".into()),
                ..ImportOptions::default()
            },
        )
        .unwrap_err();
        assert_eq!(e.code, ErrorCode::NotFound);
        assert!(decks::list(&db2).unwrap().is_empty());
    }

    /// Un deck con una propia vinculada, una de Scryfall y su reverso propio.
    fn mixed_deck(db: &Db, s: &BlobStore) -> Deck {
        let mut d = deck_with_images(db, s);
        d.cards[0].source = CardSource::Custom {
            scryfall_id: Some("bolt".into()),
            external: None,
        };
        d.cards[0].meta.name = "Lightning Bolt".into();
        let scryfall_image = s
            .put_bytes(db, &png(20, 28, 5), ImageOrigin::ScryfallPng)
            .unwrap();
        d.cards.push(DeckCard {
            id: "c2".into(),
            source: CardSource::Scryfall {
                scryfall_id: "sol".into(),
            },
            front: Some(scryfall_image),
            ..d.cards[0].clone()
        });
        d.cards[1].meta.name = "Sol Ring".into();
        decks::save(db, &d).unwrap();
        d
    }

    /// Un PNG con detalle, grande de sobra para que `compactar` lo cambie.
    fn photo(seed: u32, alpha: u8) -> Vec<u8> {
        let mut x = seed;
        let img = image::RgbaImage::from_fn(400, 300, |i, j| {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let r = (x >> 28) as u8;
            image::Rgba([
                (i / 2) as u8 + r,
                (j / 2) as u8 + r,
                ((i + j) / 4) as u8 + r,
                alpha,
            ])
        });
        proxy_core::imaging::encode::png(&img).unwrap()
    }

    /// Un deck con una carta propia, otra con transparencia y el reverso.
    fn deck_to_optimize(db: &Db, s: &BlobStore) -> Deck {
        let opaque = s
            .put_bytes(db, &photo(1, 255), ImageOrigin::Upload)
            .unwrap();
        let back_image = s
            .put_bytes(db, &photo(2, 255), ImageOrigin::Upload)
            .unwrap();
        let mut d = deck_with_images(db, s);
        d.cards[0].front = Some(opaque);
        d.default_back = Some(back_image);
        let with_alpha = s
            .put_bytes(db, &photo(3, 200), ImageOrigin::Upload)
            .unwrap();
        let mut another = d.cards[0].clone();
        another.id = "alfa".into();
        another.front = Some(with_alpha);
        d.cards.push(another);
        decks::save(db, &d).unwrap();
        d
    }

    #[test]
    fn optimized_converts_opaque_pngs_without_touching_store() {
        let (dir, db, s) = environment();
        let d = deck_to_optimize(&db, &s);
        let original = dir.path().join("o.pbdeck");
        let optimized_path = dir.path().join("l.pbdeck");
        let b_original = export_with(&d, &original, &s, &db, Mode::Original).unwrap();
        let b_optimized = export_with(&d, &optimized_path, &s, &db, Mode::Optimized).unwrap();
        assert!(b_optimized < b_original, "{b_optimized} < {b_original}");
        assert!(
            estimated_size(&d, &s, &db, Mode::Optimized)
                < estimated_size(&d, &s, &db, Mode::Original)
        );
        // Lo de aquí sigue igual: el mismo deck y las mismas imágenes.
        assert_eq!(decks::open(&db, &d.id).unwrap(), d);
        for h in deck_blobs(&d) {
            assert!(s.locate(&db, &h).unwrap().is_some());
        }
        // Lo dice el paquete, y el original no.
        let r = read_summary(std::fs::File::open(&optimized_path).unwrap()).unwrap();
        assert!(r.optimized);
        assert!(
            !read_summary(std::fs::File::open(&original).unwrap())
                .unwrap()
                .optimized
        );
        // El mismo deck da el mismo fichero: se puede volver a enviar sin
        // que haya imágenes nuevas.
        let again = dir.path().join("l2.pbdeck");
        export_with(&d, &again, &s, &db, Mode::Optimized).unwrap();
        assert_eq!(
            std::fs::read(&optimized_path).unwrap(),
            std::fs::read(&again).unwrap()
        );

        let (_d2, db2, s2) = environment();
        let n = import(std::fs::File::open(&optimized_path).unwrap(), &s2, &db2).unwrap();
        let mime = |h: &str| s2.blob_record(&db2, h).unwrap().unwrap().ext;
        assert_eq!(mime(&n.cards[0].front.as_ref().unwrap().blob), "jpg");
        assert_eq!(mime(&n.default_back.as_ref().unwrap().blob), "jpg");
        // Sus medidas son las de antes: el encuadre no cambia.
        assert_eq!(n.cards[0].front.as_ref().unwrap().width, 400);
        // La de la transparencia sigue en PNG, con su huella de siempre.
        let with_alpha = n.cards.iter().find(|c| {
            c.front.is_some() && {
                let h = &c.front.as_ref().unwrap().blob;
                d.cards
                    .iter()
                    .any(|o| o.front.as_ref().is_some_and(|f| f.blob == *h))
            }
        });
        assert!(with_alpha.is_some());
        assert_eq!(
            mime(&with_alpha.unwrap().front.as_ref().unwrap().blob),
            "png"
        );
        for h in deck_blobs(&n) {
            assert!(s2.locate(&db2, &h).unwrap().is_some(), "falta {h}");
        }
    }

    #[test]
    fn two_identical_pngs_become_one_jpeg() {
        use image::ImageEncoder;
        let (dir, db, s) = environment();
        let mut d = deck_to_optimize(&db, &s);
        // Los mismos píxeles en otro PNG: otra huella y el mismo JPEG.
        let img = proxy_core::imaging::decode::decode(&photo(1, 255)).unwrap();
        let mut other = Vec::new();
        image::codecs::png::PngEncoder::new_with_quality(
            &mut other,
            image::codecs::png::CompressionType::Best,
            image::codecs::png::FilterType::NoFilter,
        )
        .write_image(
            img.as_raw(),
            img.width(),
            img.height(),
            image::ExtendedColorType::Rgba8,
        )
        .unwrap();
        let twin = s.put_bytes(&db, &other, ImageOrigin::Upload).unwrap();
        assert_ne!(Some(&twin), d.cards[0].front.as_ref());
        d.cards[1].front = Some(twin);
        decks::save(&db, &d).unwrap();
        let path = dir.path().join("g.pbdeck");
        export_with(&d, &path, &s, &db, Mode::Optimized).unwrap();
        let (_d2, db2, s2) = environment();
        let n = import(std::fs::File::open(&path).unwrap(), &s2, &db2).unwrap();
        assert_eq!(
            n.cards[0].front.as_ref().unwrap().blob,
            n.cards[1].front.as_ref().unwrap().blob
        );
    }

    #[test]
    fn writing_can_be_cancelled_midway() {
        let (dir, db, s) = environment();
        let d = deck_to_optimize(&db, &s);
        let path = dir.path().join("c.pbdeck");
        let e =
            export_to_file(&d, &path, &s, &db, Mode::Optimized, &|made, _| made == 0).unwrap_err();
        assert_eq!(e.code, ErrorCode::Cancelled);
    }

    #[test]
    fn replace_fingerprints_reaches_all_json() {
        let mut v = serde_json::json!({
            "a": "viejo",
            "b": [{ "c": "viejo" }, "otro"],
            "d": 1,
        });
        let changes = BTreeMap::from([("viejo".to_string(), "nuevo".to_string())]);
        replace_fingerprints(&mut v, &changes);
        assert_eq!(
            v,
            serde_json::json!({ "a": "nuevo", "b": [{ "c": "nuevo" }, "otro"], "d": 1 })
        );
    }

    #[test]
    fn only_originals_skips_custom_images_and_is_smaller() {
        let (dir, db, s) = environment();
        let d = mixed_deck(&db, &s);
        let full = dir.path().join("con.pbdeck");
        let without = dir.path().join("sin.pbdeck");
        let b_with = export_with(&d, &full, &s, &db, Mode::Original).unwrap();
        let b_without = export_with(&d, &without, &s, &db, Mode::WithoutProxies).unwrap();
        assert!(b_without < b_with, "{b_without} < {b_with}");
        assert!(
            estimated_size(&d, &s, &db, Mode::WithoutProxies)
                < estimated_size(&d, &s, &db, Mode::Original)
        );

        // Recibir «solo originales» un paquete con proxies: la propia pasa a
        // su carta de Scryfall, sin imagen, y su imagen no se guarda.
        let (_d2, db2, s2) = environment();
        let n = import_from(
            &full,
            &s2,
            &db2,
            &ImportOptions {
                only_originals: true,
                ..ImportOptions::default()
            },
        );
        assert_eq!(
            n.cards[0].source,
            CardSource::Scryfall {
                scryfall_id: "bolt".into()
            }
        );
        assert!(n.cards[0].front.is_none());
        assert!(
            n.cards[1].front.is_some(),
            "la de Scryfall conserva su imagen"
        );
        let own = d.cards[0].front.as_ref().unwrap();
        assert!(s2.locate(&db2, &own.blob).unwrap().is_none());
        assert_eq!(
            proxy_core::share::pending(&n).len(),
            1,
            "falta bajar una imagen"
        );
        // El reverso propio del deck se cambia por el de la app.
        assert_eq!(
            n.default_back.as_ref().unwrap().origin,
            ImageOrigin::Generated
        );

        // El paquete ya escrito sin proxies da lo mismo al importarlo normal.
        let (_d3, db3, s3) = environment();
        let m = import_from(&without, &s3, &db3, &ImportOptions::default());
        assert_eq!(m.cards[0].source, n.cards[0].source);
    }

    #[test]
    fn summary_reads_manifest_without_importing() {
        let (dir, db, s) = environment();
        let d = mixed_deck(&db, &s);
        let path = dir.path().join("a.pbdeck");
        export(&d, &path, &s, &db).unwrap();
        let r = read_summary(std::fs::File::open(&path).unwrap()).unwrap();
        assert_eq!(r.name, "Mi deck");
        assert_eq!(r.cards, 2);
        assert!(r.proxies);
        assert_eq!(r.lineage.as_deref(), Some(d.id.as_str()));
        assert!(r.updated_at.is_some());
        assert!(r
            .cover
            .as_ref()
            .is_some_and(|p| p.starts_with(&[0xff, 0xd8])));
        // Sin proxies, ya no.
        let without = dir.path().join("sin.pbdeck");
        export_with(&d, &without, &s, &db, Mode::WithoutProxies).unwrap();
        assert!(
            !read_summary(std::fs::File::open(&without).unwrap())
                .unwrap()
                .proxies
        );
        assert!(read_summary(std::io::Cursor::new(handmade_zip(&[]))).is_err());
    }

    #[test]
    fn missing_manifest_or_other_format_is_rejected() {
        let (_d, db, s) = environment();
        assert!(import(std::io::Cursor::new(handmade_zip(&[])), &s, &db).is_err());
        let m = br#"{"format":"otra-cosa","version":1,"deck":null}"#.to_vec();
        assert!(import(
            std::io::Cursor::new(handmade_zip(&[("manifest.json", m)])),
            &s,
            &db
        )
        .is_err());
    }
}
