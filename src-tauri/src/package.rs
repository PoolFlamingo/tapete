//! **`.tapdeck` packages**: a deck with all its images in a ZIP, to take it to another device.
//!
//! - `manifest.json`: `{ format: "tapete-deck", version: 4, deck, collections, library, images }`.
//! - Every image the deck uses, once, in a folder per kind and named after its card
//!   (`package_layout.rs`: `cards/`, `tokens/`, `backs/`, `art/`, `before/`, `emblems/`). `images`
//!   says where each one is, by its hash.
//!
//! 🛑 Up to 4.2 the file was a `.pbdeck`: format `proxy-builder-deck`, version 3 at most, and every
//! image in `blobs/<sha256>.<ext>`. It is still read, and it is what is sent to a device with 4.2
//! or earlier ([`Format::Legacy`]).
//!
//! Version 3 (4.1.2) has English names; versions 1 and 2 are still read through aliases, and an
//! earlier app rejects 3.
//!
//! Version 2 carries card editor designs and the collections they use; a 1.x app rejects it
//! (`version > VERSION`). Imported fonts and packs do not travel: on the other device the house
//! ones are used.
//!
//! Since 3.3, `library` also carries the deck **lineage** and the time of its version
//! (`store::lineage`) and the chosen cover, and a package can be written and read **without
//! proxies** (`tapete_core::share`). The fields are optional: an old package is imported as a new
//! deck, and an old app ignores the new ones.
//!
//! A package can be **optimized** ([`Mode::Optimized`]): the PNGs without transparency travel as
//! JPEG with the same dimensions and the manifest points to their new hashes. The store of whoever
//! shares does not change. For an old app it is a normal package: it only carries JPEG instead of
//! PNG.
//!
//! 🛑 When importing nothing is trusted: entries with odd paths (zip-slip) are rejected, every image
//! has to give the hash its name says and the deck is born with new ids.
//!
//! 🛑 A package has no size cap, so it is **never held whole in memory**: it is read and written
//! image by image, and what rules is the free disk space. If an image goes wrong halfway, the
//! earlier ones stay in the store with nobody using them and the cleanup collects them
//! (`BlobStore::gc`): the deck never comes into existence.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Seek, Write};
use std::path::Path;

use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tapete_core::design::model::Collection;
use tapete_core::imaging::compact;
use tapete_core::model::{BackSpec, Deck};
use ts_rs::TS;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::error::{AppError, AppResult, ErrorCode};
use crate::package_layout;
use crate::store::blobs::{is_fingerprint, BlobRecord, BlobStore};
use crate::store::db::Db;
use crate::store::missing_cards::MissingCard;
use crate::store::{collections, combos, decks, game_lists, lineage, missing_cards, tags};
use table_engine::list::GameList;

pub const FORMAT: &str = "tapete-deck";
pub const VERSION: u32 = 4;
/// What 4.2 and earlier wrote, and the only thing they read.
const LEGACY_FORMAT: &str = "proxy-builder-deck";
const LEGACY_VERSION: u32 = 3;

/// In which form the package is written.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Format {
    #[default]
    Current,
    /// For a device with 4.2 or earlier (`transfer/`): its format and everything in `blobs/`.
    Legacy,
}

/// Cap per image when decompressing (a 12,000 px PNG fits with room to spare). It is per image, not
/// per package: it stops compression bombs.
const MAX_ENTRY: u64 = 512 * 1024 * 1024;
/// Cap of the manifest: the text of a deck, without images.
const MAX_MANIFEST: u64 = 128 * 1024 * 1024;
/// Caps on what a manifest says: far above any real deck.
const MAX_CARDS: usize = 100_000;
const MAX_NAME: usize = 500;
const MAX_NOTES: usize = 1024 * 1024;
const MAX_LISTS: usize = 1_000;
const MAX_TAGS: usize = 1_000;
const MAX_COLLECTIONS: usize = 1_000;
/// The JPEG quality of an optimized package: at print size it does not show.
const OPTIMIZED_QUALITY: u8 = 92;
/// That of the "before" images of a design: they are only good for removing it.
const BEFORE_QUALITY: u8 = 85;
/// What each quality usually weighs per pixel, measured with real art: to say how much the package
/// will weigh without having to compress it.
const OPTIMIZED_BYTES_PER_PIXEL: f64 = 0.33;
const BEFORE_BYTES_PER_PIXEL: f64 = 0.24;
/// How many images are held in memory at once, at most.
const MAX_BATCH: usize = 16;

/// How a deck goes in its package.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "PackageMode")]
pub enum Mode {
    /// With its images as they are.
    #[default]
    Original,
    /// With the PNGs without transparency as JPEG.
    #[serde(alias = "optimizado")]
    Optimized,
    /// Only what can be downloaded again (`tapete_core::share`).
    #[serde(alias = "sinProxies")]
    WithoutProxies,
}

#[derive(Serialize, Deserialize)]
struct Manifest {
    format: String,
    version: u32,
    deck: Deck,
    /// The collections the deck designs use.
    #[serde(default)]
    #[serde(alias = "colecciones")]
    collections: Vec<Collection>,
    /// Since 2.2: tags (name and color) and notes of the deck. An earlier app ignores it.
    #[serde(default)]
    #[serde(alias = "biblioteca")]
    library: Option<Library>,
    /// Where each image is in the package, by its hash. Up to version 3 the path said it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    images: BTreeMap<String, String>,
}

#[derive(Serialize, Deserialize, Default)]
struct Library {
    #[serde(default)]
    #[serde(alias = "etiquetas")]
    tags: Vec<PackageTag>,
    #[serde(default)]
    #[serde(alias = "notas")]
    notes: String,
    /// The deck language chosen by hand (since 2.3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "idioma")]
    language: Option<String>,
    /// The format chosen by hand (since 4.1.2). An earlier app ignores it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "deckKind", alias = "clase")]
    deck_kind: Option<tapete_core::stats::DeckKind>,
    /// The combos that are not meant (since 4.3). An earlier app ignores them.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    #[serde(rename = "dismissedCombos")]
    dismissed_combos: BTreeSet<String>,
    /// Marked as experimental (since 4.4). An earlier app ignores it, and the cards written by hand
    /// are for it unlinked images.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    experimental: bool,
    /// The cards of the list that were not found (since 4.3). An earlier app ignores them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[serde(rename = "missingCards")]
    missing_cards: Vec<MissingCard>,
    /// The game lists (game table), with the copy ids of the deck.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[serde(rename = "gameLists", alias = "listas")]
    game_lists: Vec<GameList>,
    /// The deck lineage (`store::lineage`): the same in all its copies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "linaje")]
    lineage: Option<String>,
    /// The time (ms) when the content of this version was last changed, on the device where it was
    /// changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "updatedAt", alias = "actualizado")]
    updated_at: Option<i64>,
    /// The card chosen as cover (its id in the package deck).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "portada")]
    cover: Option<String>,
    /// It carries images compressed for sharing: whoever receives it does not have the originals.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[serde(alias = "optimizado")]
    optimized: bool,
}

#[derive(Serialize, Deserialize)]
struct PackageTag {
    #[serde(alias = "nombre")]
    name: String,
    color: String,
    /// Since 3.2.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "icono")]
    icon: Option<String>,
}

fn invalid(reason: &str) -> AppError {
    AppError::new(ErrorCode::InvalidInput).with("reason", reason)
}

fn from_zip(e: zip::result::ZipError) -> AppError {
    match e {
        zip::result::ZipError::Io(e) => e.into(),
        other => invalid("zip").with("detail", other),
    }
}

/// The hashes of all the images a deck uses.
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

/// The collections the designs of a deck use.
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

/// The deck images worth trying to compress, with their quality. Not the Scryfall ones: they have
/// transparent corners.
pub(crate) fn qualities_for(
    deck: &Deck,
    blobs: &BlobStore,
    db: &Db,
) -> AppResult<BTreeMap<String, u8>> {
    let mut c: BTreeMap<String, u8> = BTreeMap::new();
    // First the "before" ones: if that image is also used somewhere else, the quality of that other
    // place rules.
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

/// Replaces every hash in the whole JSON with the new one: this way no reference is left out, not
/// even those added to the model later.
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

/// An image as it goes in the package.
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

/// `advance(done, total)` is called after each batch of images; if it returns `false`, writing
/// stops (`Cancelled`).
fn write<W: Write + Seek>(
    w: W,
    deck: &Deck,
    blobs: &BlobStore,
    db: &Db,
    optimize: bool,
    format: Format,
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
    // Each image with its name in the package (the old format names it when it is written: its
    // hash may change). One the layout does not know goes by its hash rather than being lost.
    let mut names = package_layout::paths(deck, &cols);
    names.retain(|(h, _)| all.remove(h));
    names.extend(all.into_iter().map(|h| (h.clone(), format!("other/{h}"))));
    let file_paths = names
        .iter()
        .map(|(h, name)| {
            let (path, _) = blobs
                .locate(db, h)?
                .ok_or_else(|| AppError::new(ErrorCode::NotFound).with("blob", h))?;
            Ok((h.as_str(), name.as_str(), path))
        })
        .collect::<AppResult<Vec<_>>>()?;

    // Fixed date: the same deck gives the same file.
    let date = zip::DateTime::default();
    let deflate = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .last_modified_time(date);
    let stored = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Stored)
        .last_modified_time(date);

    // The images, a few at a time. The manifest goes afterwards: it needs the new hashes (it is
    // read by its name, the order does not matter).
    let total = file_paths.len() as u32;
    let cancelled = || AppError::new(ErrorCode::Cancelled);
    if !advance(0, total) {
        return Err(cancelled());
    }
    let batch = rayon::current_num_threads().clamp(1, MAX_BATCH);
    let mut changes = BTreeMap::new();
    let mut images = BTreeMap::new();
    let mut made = 0u32;
    for chunk in file_paths.chunks(batch) {
        let prepared = chunk
            .par_iter()
            .map(|(h, name, path)| Ok((*name, prepare_image(h, path, qualities.get(*h).copied())?)))
            .collect::<AppResult<Vec<_>>>()?;
        made += prepared.len() as u32;
        for (name, img) in prepared {
            // Two PNGs with the same pixels give the same JPEG: it goes once.
            if !images.contains_key(&img.hash) {
                let name = match format {
                    Format::Current => format!("{name}.{}", img.ext),
                    Format::Legacy => format!("blobs/{}.{}", img.hash, img.ext),
                };
                zip.start_file(name.as_str(), stored).map_err(from_zip)?;
                zip.write_all(&img.bytes)?;
                images.insert(img.hash.clone(), name);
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
        experimental: decks::experimental_of(db, &deck.id)?,
        dismissed_combos: combos::dismissed(db, &deck.id)?,
        missing_cards: missing_cards::noted(db, &deck.id)?,
        game_lists: game_lists::of_deck(db, &deck.id)?,
        lineage: Some(lineage_value.lineage),
        updated_at: Some(lineage_value.updated_at),
        cover: decks::cover_of(db, &deck.id)?,
        optimized: !changes.is_empty(),
    };
    let (mark, version, images) = match format {
        Format::Current => (FORMAT, VERSION, images),
        Format::Legacy => (LEGACY_FORMAT, LEGACY_VERSION, BTreeMap::new()),
    };
    let manifest = Manifest {
        format: mark.into(),
        version,
        deck: deck.clone(),
        collections: cols,
        library: Some(library),
        images,
    };
    let internal = |e: serde_json::Error| AppError::new(ErrorCode::Internal).with("detail", e);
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

/// Writes the package of a deck (all at once: a half one is never left).
pub fn export(deck: &Deck, destination: &Path, blobs: &BlobStore, db: &Db) -> AppResult<u64> {
    export_with(deck, destination, blobs, db, Mode::Original)
}

/// The same, in any of the modes.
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
    let done = export_to_file(deck, &partial, blobs, db, mode, Format::Current, &|_, _| {
        true
    })
    .and_then(|n| {
        std::fs::rename(&partial, destination)?;
        Ok(n)
    });
    if done.is_err() {
        let _ = std::fs::remove_file(&partial);
    }
    done
}

/// Writes the package directly to a file (for sending it: without holding it whole in memory, a few
/// images at a time), reporting progress. The caller deletes it afterwards.
pub fn export_to_file(
    deck: &Deck,
    destination: &Path,
    blobs: &BlobStore,
    db: &Db,
    mode: Mode,
    format: Format,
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
        format,
        advance,
    )?;
    w.flush()?;
    w.get_ref().sync_all()?;
    Ok(std::fs::metadata(destination)?.len())
}

fn for_mode(deck: &Deck, mode: Mode) -> Deck {
    if mode == Mode::WithoutProxies {
        tapete_core::share::without_proxies(deck)
    } else {
        deck.clone()
    }
}

/// What an image usually weighs as JPEG, without compressing it.
pub(crate) fn jpeg_weight(f: &BlobRecord, quality: u8) -> u64 {
    let per_pixel = if quality == BEFORE_QUALITY {
        BEFORE_BYTES_PER_PIXEL
    } else {
        OPTIMIZED_BYTES_PER_PIXEL
    };
    let jpeg = (f64::from(f.width) * f64::from(f.height) * per_pixel) as u64;
    jpeg.min(f.bytes)
}

/// What the deck package would weigh in this mode, for the offer, without building anything: the
/// sum of its images (they come already compressed) and, in `Optimized`, what those that are going
/// to change usually weigh as JPEG. It is an estimate: a PNG with transparency does not change, but
/// finding that out requires reading it.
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

/// A whole entry in memory, with its cap and without going past what it claims to measure.
fn read_entry<R: Read + Seek>(zip: &mut ZipArchive<R>, i: usize, cap: u64) -> AppResult<Vec<u8>> {
    let mut f = zip.by_index(i).map_err(from_zip)?;
    let claimed_size = f.size();
    if claimed_size > cap {
        return Err(invalid("size"));
    }
    let mut v = Vec::with_capacity(claimed_size as usize);
    (&mut f).take(claimed_size + 1).read_to_end(&mut v)?;
    if v.len() as u64 > claimed_size {
        return Err(invalid("size"));
    }
    Ok(v)
}

/// What is done with the package deck in this library.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum ImportTarget {
    /// A new deck that keeps the lineage of the one it came from (if it had one).
    #[default]
    NewDeck,
    /// "Keep both": a new, separate deck (another lineage, like a duplicate): it is no longer the
    /// same deck as the one over there.
    KeepBoth,
    /// "Replace the one here": this deck (its id).
    Replace(String),
}

/// How to import a package.
#[derive(Debug, Clone, Default)]
pub struct ImportOptions {
    /// Keep only the original cards (`share::without_proxies`): neither the custom images nor the
    /// collections are saved.
    pub only_originals: bool,
    pub destination: ImportTarget,
}

/// Imports a package and returns the new deck (already saved).
pub fn import<R: Read + Seek>(r: R, blobs: &BlobStore, db: &Db) -> AppResult<Deck> {
    import_with(r, blobs, db, &ImportOptions::default())
}

/// A lineage from outside is only valid if it is short and made of the characters of an id.
fn valid_lineage(l: &str) -> bool {
    !l.is_empty()
        && l.len() <= 64
        && l.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Checks the outside manifest before doing anything with it.
fn validate_manifest(m: &Manifest) -> AppResult<()> {
    if ![FORMAT, LEGACY_FORMAT].contains(&m.format.as_str()) {
        return Err(invalid("format"));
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
        Err(invalid("manifest"))
    }
}

/// A name from outside, without control characters (line breaks break the library and file names).
fn clean_deck_name(n: &str) -> String {
    let clean: String = n.chars().filter(|c| !c.is_control()).collect();
    clean.trim().to_string()
}

/// What the package says about itself, without touching the library: the manifest and where each
/// image is (they are read later, one by one).
struct ParsedPackage {
    manifest: Manifest,
    images: BTreeMap<String, usize>,
}

fn read_package<R: Read + Seek>(zip: &mut ZipArchive<R>) -> AppResult<ParsedPackage> {
    let mut manifest_index = None;
    let mut images = BTreeMap::new();
    let mut entries = BTreeMap::new();
    for i in 0..zip.len() {
        let f = zip.by_index_raw(i).map_err(from_zip)?;
        // `enclosed_name` rejects `..` and absolute paths.
        let name = f
            .enclosed_name()
            .and_then(|p| p.to_str().map(|s| s.replace('\\', "/")))
            .ok_or_else(|| invalid("path"))?;
        if name == "manifest.json" {
            manifest_index = Some(i);
        } else if let Some(rest) = name.strip_prefix("blobs/") {
            let hash = rest.split('.').next().unwrap_or_default();
            if !is_fingerprint(hash) || rest.contains('/') {
                return Err(invalid("path"));
            }
            images.insert(hash.to_string(), i);
        } else {
            entries.insert(name, i);
        }
    }
    let i = manifest_index.ok_or_else(|| invalid("manifest"))?;
    let bytes = read_entry(zip, i, MAX_MANIFEST)?;
    let m: Manifest = serde_json::from_slice(&bytes).map_err(|_| invalid("manifest"))?;
    validate_manifest(&m)?;
    // Since version 4 the manifest says where each image is. Entries it does not name are ignored,
    // and what it names is not trusted either: the hash is checked on reading it.
    for (hash, path) in &m.images {
        if !is_fingerprint(hash) {
            return Err(invalid("path"));
        }
        if let Some(&i) = entries.get(path) {
            images.insert(hash.clone(), i);
        }
    }
    Ok(ParsedPackage {
        manifest: m,
        images,
    })
}

/// Imports a package with these options and returns the saved deck.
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
    // The deck that is going to be replaced has to exist before touching anything.
    let local = match &op.destination {
        ImportTarget::Replace(id) => Some(decks::open(db, id)?),
        _ => None,
    };
    let mut deck = m.deck;
    deck.name = clean_deck_name(&deck.name);
    let mut cols = m.collections;
    if op.only_originals {
        deck = tapete_core::share::without_proxies(&deck);
        cols.clear();
        if deck.default_back.is_none() {
            deck.default_back = Some(blobs.generic_back(db)?);
        }
    }
    // Only the images the deck uses are saved (and the emblems of its collections).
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
        return Err(invalid("missing_image").with("blob", missing));
    }
    // Only those that are not there yet, and if they fit. What each entry claims to measure is
    // trustworthy: reading does not go past it (`read_entry`).
    let mut new_ones = Vec::new();
    let mut total = 0u64;
    for h in &needed {
        if let Some(&i) = images.get(h).filter(|_| !already_present(h)) {
            total = total.saturating_add(zip.by_index_raw(i).map_err(from_zip)?.size());
            new_ones.push((h, i));
        }
    }
    if !blobs.fits(total) {
        return Err(invalid("no_space"));
    }
    for (h, i) in new_ones {
        let bytes = read_entry(&mut zip, i, MAX_ENTRY)?;
        let actual: String = Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        if actual != *h {
            return Err(invalid("fingerprint").with("blob", h));
        }
        blobs.put_bytes(db, &bytes, deck_image_origin(&deck, h))?;
    }

    // The collections: if there is already one with the same id, that of this device stays.
    let existing: BTreeSet<String> = collections::list(db)?.into_iter().map(|c| c.id).collect();
    for col in cols {
        if !existing.contains(&col.id) {
            collections::save(db, &col)?;
        }
    }

    // New ids for the copies; the game lists follow them.
    let mut new_ids = std::collections::BTreeMap::new();
    for c in &mut deck.cards {
        let id = uuid::Uuid::new_v4().to_string();
        new_ids.insert(std::mem::replace(&mut c.id, id.clone()), id);
    }
    match &local {
        // Replace: the id and the name belong to this device.
        Some(l) => {
            deck.id = l.id.clone();
            deck.name = l.name.clone();
        }
        None => {
            deck.id = uuid::Uuid::new_v4().to_string();
            let existing = decks::list(db)?;
            if existing.iter().any(|d| d.name == deck.name) {
                deck.name = format!("{} (imported)", deck.name);
            }
        }
    }
    // When replacing, what is here before touching it: if anything that follows fails, it is put
    // back as it was (each step asks for the connection on its own, so it does not fit in a single
    // transaction).
    let copy = match &local {
        Some(l) => Some(LocalCopy::of(db, l)?),
        None => None,
    };
    decks::save(db, &deck)?;
    let fresh = local.is_none();
    // What follows, if it fails, does not leave a half deck: the new one is deleted and the
    // replaced one goes back to how it was.
    let rest = (|| -> AppResult<()> {
        let b = m.library.unwrap_or_default();
        let remap = |ids: &[String]| -> Vec<String> {
            ids.iter()
                .filter_map(|i| {
                    new_ids
                        .get(i)
                        .or_else(|| missing_cards::is_missing_id(i).then_some(i))
                        .cloned()
                })
                .collect()
        };
        // The lineage.
        let own = lineage::of(db, &deck.id)?;
        let lineage_value = match (
            &op.destination,
            b.lineage.as_deref().filter(|l| valid_lineage(l)),
        ) {
            (ImportTarget::NewDeck, Some(l)) => l.to_string(),
            // The same deck as here, or a separate one: its own.
            _ => own.lineage,
        };
        let timestamp = b.updated_at.unwrap_or(own.updated_at);
        lineage::set(db, &deck.id, &lineage_value, timestamp)?;
        // The cards that were not found go with the list: those of the package.
        missing_cards::set(db, &deck.id, &b.missing_cards)?;
        // The game lists: the ones here pointed to card ids that no longer exist, so the package
        // ones are taken.
        if !fresh {
            for l in game_lists::of_deck(db, &deck.id)? {
                game_lists::remove(db, &deck.id, &l.id)?;
            }
        }
        for l in &b.game_lists {
            // A list that cannot be saved (without a name, made by hand) does not leave the deck
            // half done: it is skipped.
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
        // The cover: the one it brings (with the new id) or none.
        let cover = b.cover.as_deref().and_then(|p| new_ids.get(p));
        tags::set_cover(db, &deck.id, cover.map(String::as_str))?;
        if !fresh {
            // Tags, favorite, notes, language and history belong to this device: they are not
            // touched.
            return Ok(());
        }
        // The tags: those of this device with the same name, or new ones.
        let mut ids = Vec::new();
        for e in &b.tags {
            if let Ok(t) = tags::create(db, &e.name, &e.color) {
                // That of this device rules; it only gets it if it had none.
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
        // A language this device does not know is ignored.
        if let Some(l) = b.language.as_deref() {
            let _ = tags::set_language(db, std::slice::from_ref(&deck.id), Some(l));
        }
        if b.experimental {
            tags::set_experimental(db, std::slice::from_ref(&deck.id), true)?;
        }
        if let Some(k) = b.deck_kind {
            tags::set_kind(db, std::slice::from_ref(&deck.id), Some(k))?;
        }
        if fresh && !b.dismissed_combos.is_empty() {
            combos::replace_dismissed(db, &deck.id, &b.dismissed_combos)?;
        }
        Ok(())
    })();
    if let Err(e) = rest {
        if fresh {
            let _ = decks::delete(db, &deck.id);
        }
        if let Some(c) = copy {
            if let Err(other) = c.restore(db) {
                tracing::error!(code = ?other.code, "import: could not restore the replaced deck");
            }
        }
        return Err(e);
    }
    Ok(deck)
}

/// What "Replace" changes in a deck here, to be able to go back.
struct LocalCopy {
    deck: Deck,
    game_lists: Vec<GameList>,
    missing_cards: Vec<MissingCard>,
    cover: Option<String>,
    lineage: lineage::Lineage,
}

impl LocalCopy {
    fn of(db: &Db, deck: &Deck) -> AppResult<LocalCopy> {
        Ok(LocalCopy {
            deck: deck.clone(),
            game_lists: game_lists::of_deck(db, &deck.id)?,
            missing_cards: missing_cards::noted(db, &deck.id)?,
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
        missing_cards::set(db, id, &self.missing_cards)?;
        tags::set_cover(db, id, self.cover.as_deref())?;
        lineage::set(db, id, &self.lineage.lineage, self.lineage.updated_at)?;
        Ok(())
    }
}

/// What a package says about itself, to show it before importing it.
#[derive(Debug, Clone)]
pub struct PackageSummary {
    pub name: String,
    pub cards: u32,
    /// It carries custom images, designs or custom backs.
    pub proxies: bool,
    /// What the package would weigh with only the original cards (the sum of the images that would
    /// remain in it).
    pub originals_size: u64,
    pub lineage: Option<String>,
    pub updated_at: Option<i64>,
    /// A JPEG thumbnail of the cover.
    pub cover: Option<Vec<u8>>,
    /// It carries images compressed for sharing.
    pub optimized: bool,
}

/// Reads only the manifest (and the cover image) of a package.
pub fn read_summary<R: Read + Seek>(r: R) -> AppResult<PackageSummary> {
    let mut zip = ZipArchive::new(r).map_err(from_zip)?;
    let ParsedPackage {
        manifest: m,
        images,
    } = read_package(&mut zip)?;
    let b = m.library.unwrap_or_default();
    // The cover: the chosen one or the first card with an image.
    let card = b
        .cover
        .as_deref()
        .and_then(|p| m.deck.cards.iter().find(|c| c.id == p && c.front.is_some()))
        .or_else(|| m.deck.cards.iter().find(|c| c.front.is_some()));
    let mut cover = None;
    if let Some(f) = card.and_then(|c| c.front.as_ref()) {
        if let Some(&i) = images.get(&f.blob) {
            if let Ok(img) = read_entry(&mut zip, i, MAX_ENTRY) {
                cover = thumbnail(&img);
            }
        }
    }
    // What would remain without proxies: the images the deck keeps using.
    let remaining = deck_blobs(&tapete_core::share::without_proxies(&m.deck));
    let mut originals_size = 16 * 1024u64;
    for i in remaining.iter().filter_map(|h| images.get(h)) {
        if let Ok(f) = zip.by_index_raw(*i) {
            originals_size += f.compressed_size();
        }
    }
    Ok(PackageSummary {
        name: clean_deck_name(&m.deck.name),
        cards: m.deck.cards.len() as u32,
        proxies: tapete_core::share::proxy_summary(&m.deck).has(),
        originals_size,
        lineage: b.lineage.filter(|l| valid_lineage(l)),
        updated_at: b.updated_at,
        cover,
        optimized: b.optimized,
    })
}

/// A small JPEG thumbnail (36 px wide) of a card image.
pub fn thumbnail(bytes: &[u8]) -> Option<Vec<u8>> {
    let img = tapete_core::imaging::decode::decode(bytes).ok()?;
    let (w, h) = (img.width().max(1), img.height().max(1));
    let width = 36u32;
    let height = (u64::from(h) * u64::from(width) / u64::from(w)).clamp(1, 80) as u32;
    let small = image::imageops::thumbnail(&img, width, height);
    tapete_core::imaging::encode::jpeg(&small, 55).ok()
}

/// The origin with which the image entered the origin device (the deck says it).
fn deck_image_origin(deck: &Deck, hash: &str) -> tapete_core::model::ImageOrigin {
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
    tapete_core::model::ImageOrigin::Upload
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::blobs::tests::png;
    use tapete_core::model::*;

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
            own_data: None,
        });
        decks::save(db, &d).unwrap();
        d
    }

    fn named_entry<R: Read + Seek>(zip: &mut ZipArchive<R>, i: usize) -> (String, Vec<u8>) {
        let name = zip.by_index_raw(i).unwrap().name().unwrap().to_string();
        (name, read_entry(zip, i, MAX_ENTRY).unwrap())
    }

    /// Repeatable randomness (xorshift): a seed that fails can be tried again.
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

    /// How many rounds: few in CI, as many as wanted by hand with `TAPETE_ITERACIONES`.
    fn iterations(factory_default: u64) -> u64 {
        std::env::var("TAPETE_ITERACIONES")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(factory_default)
    }

    /// Some bytes with random changes: flip, cut, insert or overwrite with what breaks the most.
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

    /// Changes any value of the JSON into something odd.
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

    /// What is asked of a hostile package: that it never blows up, and that whatever gets in is a
    /// whole deck, with all its images.
    fn check_import(seed: u64, downloaded: Vec<u8>, s: &BlobStore, db: &Db) -> bool {
        let before = decks::list(db).unwrap().len();
        let _ = read_summary(std::io::Cursor::new(&downloaded));
        match import(std::io::Cursor::new(&downloaded), s, db) {
            Ok(d) => {
                for h in deck_blobs(&d) {
                    assert!(
                        s.locate(db, &h).unwrap().is_some(),
                        "seed {seed}: a deck got in without its image {h}"
                    );
                }
                assert!(decks::open(db, &d.id).is_ok(), "seed {seed}");
                decks::delete(db, &d.id).unwrap();
                true
            }
            Err(_) => {
                assert_eq!(
                    decks::list(db).unwrap().len(),
                    before,
                    "seed {seed}: an error left a half deck"
                );
                false
            }
        }
    }

    #[test]
    fn a_randomly_corrupted_package_never_crashes_or_half_imports() {
        let (dir, db, s) = environment();
        let d = deck_with_images(&db, &s);
        let path = dir.path().join("x.tapdeck");
        export(&d, &path, &s, &db).unwrap();
        let good = std::fs::read(&path).unwrap();
        let (_d2, db2, s2) = environment();
        let iterations = iterations(300);
        let mut accepted = 0u64;
        for seed in 1..=iterations {
            let mut rng = Rng::new(seed);
            accepted += u64::from(check_import(seed, corrupt(&mut rng, &good), &s2, &db2));
        }
        eprintln!("damaged bytes: {accepted} of {iterations} get in");
    }

    #[test]
    fn a_randomly_corrupted_manifest_never_crashes_or_half_imports() {
        let (dir, db, s) = environment();
        let d = deck_with_images(&db, &s);
        let path = dir.path().join("x.tapdeck");
        export(&d, &path, &s, &db).unwrap();
        let (_d2, db2, s2) = environment();
        let iterations = iterations(300);
        let mut accepted = 0u64;
        for seed in 1..=iterations {
            let mut rng = Rng::new(seed);
            let downloaded = rewrite_manifest(&path, |v| corrupt_json(&mut rng, v));
            accepted += u64::from(check_import(seed, downloaded, &s2, &db2));
        }
        eprintln!("damaged manifests: {accepted} of {iterations} get in");
        // If none got in, or all of them did, this would not be testing anything.
        assert!(
            accepted > 0 && accepted < iterations,
            "{accepted} of {iterations} get in"
        );
    }

    #[test]
    fn a_randomly_corrupted_image_does_not_crash_decoder() {
        let good_image = png(40, 56, 3);
        let jpeg = tapete_core::imaging::encode::jpeg(
            &tapete_core::imaging::decode::decode(&good_image).unwrap(),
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
        let path = dir.path().join("x.tapdeck");
        export(&d, &path, &s, &db).unwrap();
        for remap in [
            (|v: &mut serde_json::Value| {
                v["deck"]["name"] = "x".repeat(MAX_NAME + 1).into();
            }) as fn(&mut serde_json::Value),
            |v| v["library"]["notes"] = "x".repeat(MAX_NOTES + 1).into(),
            |v| {
                let card = v["deck"]["cards"][0].clone();
                v["deck"]["cards"] = vec![card; MAX_CARDS + 1].into();
            },
        ] {
            let p = rewrite_manifest(&path, remap);
            let (_d2, db2, s2) = environment();
            let e = import(std::io::Cursor::new(p), &s2, &db2).unwrap_err();
            assert_eq!(e.params["reason"], "manifest");
        }
        // A name with line breaks gets in clean.
        let p = rewrite_manifest(&path, |v| v["deck"]["name"] = " a\nb\u{1b} ".into());
        let (_d2, db2, s2) = environment();
        let n = import(std::io::Cursor::new(p), &s2, &db2).unwrap();
        assert_eq!(n.name, "ab");
    }

    /// A real image with a tail of padding: it weighs whatever is wanted.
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

    /// A ZIP goes past 4 GiB (ZIP64): it is written, read and not held in memory. By hand: `cargo
    /// test --lib -- --ignored --nocapture a_package_over_4gb_round_trips`.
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
                own_data: None,
            });
        }
        decks::save(&db, &d).unwrap();
        let path = dir.path().join("x.tapdeck");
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

    /// A manifest over the cap (a compression bomb) is not even read.
    #[test]
    fn a_huge_manifest_is_not_read() {
        let dir = tempfile::tempdir().unwrap();
        let huge = dir.path().join("huge.tapdeck");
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
        assert_eq!(e.params["reason"], "size");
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
        let path = dir.path().join("x.tapdeck");
        export(&d, &path, &s, &db).unwrap();
        let (_dir2, db2, s2) = environment();
        let fresh = import(std::fs::File::open(&path).unwrap(), &s2, &db2).unwrap();
        let l = game_lists::of_deck(&db2, &fresh.id).unwrap();
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].name, "Torneo");
        let id = fresh.cards[0].id.clone();
        assert_ne!(id, "c1");
        assert_eq!(l[0].commanders, vec![id.clone()]);
        assert_eq!(
            l[0].cards,
            vec![id],
            "the one that was not in the deck, out"
        );
    }

    #[test]
    fn tags_and_notes_travel() {
        let (dir, db, s) = environment();
        let d = deck_with_images(&db, &s);
        let t = tags::create(&db, "Torneo", "red").unwrap();
        tags::tag_decks(&db, std::slice::from_ref(&d.id), &[t.id], &[]).unwrap();
        combos::set_dismissed(&db, &d.id, "4896-5168", true).unwrap();
        combos::set_dismissed(&db, &d.id, "1-2", true).unwrap();
        combos::set_dismissed(&db, &d.id, "1-2", false).unwrap();
        // A card that was not found, chosen in a game list.
        let line = missing_cards::MissingLine {
            name: "Marea Nueva".into(),
            qty: 1,
            section: tapete_core::decklist::Section::Main,
        };
        missing_cards::note(&db, &d.id, &[line], true).unwrap();
        let missing = missing_cards::noted(&db, &d.id).unwrap();
        let l = GameList {
            id: String::new(),
            name: "Viernes".into(),
            commanders: vec![missing[0].id.clone()],
            cards: vec![],
        };
        game_lists::save(&db, &d.id, &l).unwrap();
        tags::set_experimental(&db, std::slice::from_ref(&d.id), true).unwrap();
        let copy = decks::duplicate(&db, &d.id, "Copia").unwrap();
        assert!(decks::experimental_of(&db, &copy.id).unwrap());
        assert_eq!(missing_cards::noted(&db, &copy.id).unwrap(), missing);
        assert_eq!(
            game_lists::of_deck(&db, &copy.id).unwrap()[0].commanders,
            l.commanders
        );
        tags::set_notes(&db, &d.id, "Mazo del viernes").unwrap();
        tags::set_language(&db, std::slice::from_ref(&d.id), Some("es")).unwrap();
        tags::set_kind(
            &db,
            std::slice::from_ref(&d.id),
            Some(tapete_core::stats::DeckKind::Commander),
        )
        .unwrap();
        let path = dir.path().join("x.tapdeck");
        export(&d, &path, &s, &db).unwrap();

        // On the other device there is already a "torneo" tag (blue): that one is used.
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
            Some(tapete_core::stats::DeckKind::Commander)
        );
        assert!(r.experimental);
        assert_eq!(tags::list(&db2).unwrap().len(), 1);
        assert_eq!(
            combos::dismissed(&db2, &fresh.id).unwrap(),
            BTreeSet::from(["4896-5168".to_string()])
        );
        assert_eq!(missing_cards::noted(&db2, &fresh.id).unwrap(), missing);
        assert_eq!(
            game_lists::of_deck(&db2, &fresh.id).unwrap()[0].commanders,
            l.commanders
        );
    }

    #[test]
    fn round_trip_on_a_clean_machine() {
        let (dir, db, s) = environment();
        let d = deck_with_images(&db, &s);
        let path = dir.path().join("x.tapdeck");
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
        // Importing again in the same place changes its name.
        let other = import(std::fs::File::open(&path).unwrap(), &s2, &db2).unwrap();
        assert_eq!(other.name, "Mi deck (imported)");
    }

    #[test]
    fn a_designed_deck_travels_with_art_and_collection() {
        use tapete_core::design::model::*;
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
        let path = dir.path().join("x.tapdeck");
        export(&d, &path, &s, &db).unwrap();

        let (_dir2, db2, s2) = environment();
        let fresh = import(std::fs::File::open(&path).unwrap(), &s2, &db2).unwrap();
        assert!(fresh.cards[0].design.is_some());
        assert!(s2.locate(&db2, &art.blob).unwrap().is_some());
        assert!(s2.locate(&db2, &slime.blob).unwrap().is_some());
        let cols = collections::list(&db2).unwrap();
        assert_eq!(cols.len(), 1);
        assert_eq!(cols[0].id, col.id);
        // The art stays protected from the cleanup on the new device.
        db2.conn()
            .unwrap()
            .execute("UPDATE blobs SET created_at = 0", [])
            .unwrap();
        s2.gc(&db2, false).unwrap();
        assert!(s2.locate(&db2, &art.blob).unwrap().is_some());
        assert!(s2.locate(&db2, &slime.blob).unwrap().is_some());
    }

    fn entry_names(path: &Path) -> Vec<String> {
        let mut zip = ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
        (0..zip.len()).map(|i| named_entry(&mut zip, i).0).collect()
    }

    /// Whoever opens the package as a ZIP finds each kind in its folder and the cards in the order
    /// of the deck, by name; and it is imported the same.
    #[test]
    fn images_go_in_folders_named_after_their_card() {
        let (dir, db, s) = environment();
        let mut d = deck_with_images(&db, &s);
        let mut seed = 10;
        let mut image = || {
            seed += 1;
            s.put_bytes(&db, &png(20, 28, seed), ImageOrigin::Upload)
                .unwrap()
        };
        let base = d.cards[0].clone();
        d.cards[0].meta.name = "Sol Ring".into();
        let mut card = |id: &str, name: &str, type_line: &str, back: BackSpec, dfc: bool| {
            let mut c = base.clone();
            c.id = id.into();
            c.front = Some(image());
            c.back = back;
            c.meta.name = name.into();
            c.meta.type_line = Some(type_line.into());
            c.meta.is_dfc = dfc;
            c
        };
        let other = |n| {
            s.put_bytes(&db, &png(20, 28, n), ImageOrigin::Upload)
                .unwrap()
        };
        let faces = card(
            "c2",
            "Fire // Ice: a/b",
            "Instant",
            BackSpec::Dfc { image: other(100) },
            true,
        );
        let own_back = card(
            "c3",
            "Forest",
            "Land",
            BackSpec::Custom { image: other(101) },
            false,
        );
        let token = card(
            "c4",
            "Wall",
            "Token Creature — Wall",
            BackSpec::DeckDefault,
            false,
        );
        let nameless = card("c5", "", "", BackSpec::DeckDefault, false);
        // A copy with the same image: it goes once.
        let mut copy = d.cards[0].clone();
        copy.id = "c6".into();
        d.cards.extend([faces, own_back, token, nameless, copy]);
        decks::save(&db, &d).unwrap();

        let path = dir.path().join("x.tapdeck");
        export(&d, &path, &s, &db).unwrap();
        assert_eq!(
            entry_names(&path),
            [
                "backs/Deck back.png",
                "cards/001 Sol Ring.png",
                "cards/002 Fire - Ice_ a_b.png",
                "cards/002 Fire - Ice_ a_b (back).png",
                "cards/003 Forest.png",
                "backs/003 Forest.png",
                "tokens/004 Wall.png",
                "cards/005.png",
                "manifest.json",
            ]
        );
        let (_d2, db2, s2) = environment();
        let there = import(std::fs::File::open(&path).unwrap(), &s2, &db2).unwrap();
        assert_eq!(deck_blobs(&there), deck_blobs(&d));
    }

    /// What is sent to a device with 4.2 or earlier is what it knows how to read.
    #[test]
    fn the_legacy_format_is_the_one_4_2_reads() {
        let (dir, db, s) = environment();
        let d = deck_with_images(&db, &s);
        let path = dir.path().join("x.pbdeck");
        export_to_file(
            &d,
            &path,
            &s,
            &db,
            Mode::Original,
            Format::Legacy,
            &|_, _| true,
        )
        .unwrap();
        let mut zip = ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let mut blobs = 0;
        for i in 0..zip.len() {
            let (name, bytes) = named_entry(&mut zip, i);
            if name == "manifest.json" {
                let m: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
                assert_eq!(m["format"], "proxy-builder-deck");
                assert_eq!(m["version"], 3);
                assert!(m.get("images").is_none());
            } else {
                let hash = name.strip_prefix("blobs/").unwrap().split('.').next();
                assert!(is_fingerprint(hash.unwrap()), "{name}");
                blobs += 1;
            }
        }
        assert_eq!(blobs, deck_blobs(&d).len());
        // And it is still read here.
        let (_d2, db2, s2) = environment();
        let there = import(std::fs::File::open(&path).unwrap(), &s2, &db2).unwrap();
        assert_eq!(deck_blobs(&there), deck_blobs(&d));
    }

    /// A manifest that points an image to another one is found out by the hash.
    #[test]
    fn a_manifest_that_swaps_images_is_rejected() {
        let (dir, db, s) = environment();
        let d = deck_with_images(&db, &s);
        let path = dir.path().join("x.tapdeck");
        export(&d, &path, &s, &db).unwrap();
        let mut zip = ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let mut entries: Vec<(String, Vec<u8>)> =
            (0..zip.len()).map(|i| named_entry(&mut zip, i)).collect();
        let manifest = entries.iter_mut().find(|e| e.0 == "manifest.json").unwrap();
        let mut m: serde_json::Value = serde_json::from_slice(&manifest.1).unwrap();
        for v in m["images"].as_object_mut().unwrap().values_mut() {
            *v = "backs/Deck back.png".into();
        }
        manifest.1 = serde_json::to_vec(&m).unwrap();
        let refs: Vec<(&str, Vec<u8>)> = entries
            .iter()
            .map(|(n, b)| (n.as_str(), b.clone()))
            .collect();
        let (_d2, db2, s2) = environment();
        let e = import(std::io::Cursor::new(handmade_zip(&refs)), &s2, &db2).unwrap_err();
        assert_eq!(e.params["reason"], "fingerprint");
    }

    #[test]
    fn same_deck_gives_same_file() {
        let (dir, db, s) = environment();
        let d = deck_with_images(&db, &s);
        let (a, b) = (dir.path().join("a.tapdeck"), dir.path().join("b.tapdeck"));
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
        let path = dir.path().join("x.tapdeck");
        export(&d, &path, &s, &db).unwrap();
        let mut zip = ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let mut entries = Vec::new();
        for i in 0..zip.len() {
            let (n, mut b) = named_entry(&mut zip, i);
            if n != "manifest.json" {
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
        let a = dir.path().join("a.tapdeck");
        export(&d, &a, &s, &db).unwrap();

        // On the second device it keeps the lineage and the version time.
        let (dir2, db2, s2) = environment();
        let on_second = import_from(&a, &s2, &db2, &ImportOptions::default());
        assert_ne!(on_second.id, d.id);
        let l2 = lineage::of(&db2, &on_second.id).unwrap();
        assert_eq!(l2, origin_value);

        // Back to the first one, it is still the same.
        let b = dir2.path().join("b.tapdeck");
        export(&on_second, &b, &s2, &db2).unwrap();
        let returned = import_from(&b, &s, &db, &ImportOptions::default());
        assert_eq!(lineage::of(&db, &returned.id).unwrap().lineage, d.id);
        assert_eq!(lineage::decks_of(&db, &d.id).unwrap().len(), 2);
    }

    #[test]
    fn keep_both_and_duplicate_get_new_lineage() {
        let (dir, db, s) = environment();
        let d = deck_with_images(&db, &s);
        let path = dir.path().join("a.tapdeck");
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
        assert_eq!(separate.name, "Mi deck (imported)");
        assert_eq!(lineage::of(&db, &separate.id).unwrap().lineage, separate.id);
        let copy = decks::duplicate(&db, &d.id, "copia").unwrap();
        assert_eq!(lineage::of(&db, &copy.id).unwrap().lineage, copy.id);
        assert_eq!(lineage::decks_of(&db, &d.id).unwrap().len(), 1);
    }

    /// Rewrites the manifest of a package (to imitate the old ones).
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
        let path = dir.path().join("a.tapdeck");
        export(&d, &path, &s, &db).unwrap();

        // 3.2.3: the library data without lineage, time or cover.
        let v3 = rewrite_manifest(&path, |m| {
            let b = m["library"].as_object_mut().unwrap();
            b.remove("lineage");
            b.remove("updatedAt");
            b.remove("cover");
        });
        // 2.7.2: neither lists nor icons (nor the pre-2.2 `library`).
        let v2 = rewrite_manifest(&path, |m| {
            m.as_object_mut().unwrap().remove("library");
        });
        for (name, bytes) in [("3.2.3", v3), ("2.7.2", v2)] {
            let (_d2, db2, s2) = environment();
            let fresh = import(std::io::Cursor::new(bytes), &s2, &db2).unwrap_or_else(|e| {
                panic!("the {name} package does not import: {e:?}");
            });
            assert_eq!(fresh.cards.len(), 1, "{name}");
            // Without lineage: it counts as a new deck (its own).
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
        let path = dir.path().join("a.tapdeck");
        export(&d, &path, &s, &db).unwrap();
        let bad = rewrite_manifest(&path, |m| {
            m["library"]["lineage"] = serde_json::json!("x'; DROP TABLE decks; --");
        });
        let (_d2, db2, s2) = environment();
        let n = import(std::io::Cursor::new(bad), &s2, &db2).unwrap();
        assert_eq!(lineage::of(&db2, &n.id).unwrap().lineage, n.id);
    }

    #[test]
    fn replace_keeps_local_data_and_takes_cards_lists_and_cover() {
        // The origin device: a deck with two cards, a list and a cover.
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
        let path = dir.path().join("a.tapdeck");
        export(&d, &path, &s, &db).unwrap();

        // This device: the same deck (first version), with its own things.
        let (_dir2, db2, s2) = environment();
        let first_one = {
            let mut old_one = d.clone();
            old_one.cards.truncate(1);
            let r = dir.path().join("old.tapdeck");
            // The first version travels first.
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
        // A game of the history points to the deck.
        db2.conn()
            .unwrap()
            .execute_batch(&format!(
                "INSERT INTO games (id, started, finished, format, mode, players, winners, how, rounds, duration_ms, catalog_version)
                   VALUES ('p1', 1, 2, '\"commander\"', '\"solitario\"', '[]', '[]', 'x', 1, 1, 1);
                 INSERT INTO game_decks (game_id, player, deck_id, placing) VALUES ('p1', 0, '{}', 1);",
                first_one.id
            ))
            .unwrap();

        // Replace.
        let done = import_from(
            &path,
            &s2,
            &db2,
            &ImportOptions {
                destination: ImportTarget::Replace(first_one.id.clone()),
                ..ImportOptions::default()
            },
        );
        assert_eq!(done.id, first_one.id, "keeps the id");
        let now = decks::open(&db2, &first_one.id).unwrap();
        assert_eq!(now.cards.len(), 2, "takes the cards");
        assert_eq!(now.name, "Mi nombre", "keeps the name from here");
        let r = decks::list(&db2).unwrap();
        let r = r.iter().find(|x| x.id == first_one.id).unwrap();
        assert_eq!(r.tags, vec![t.id], "keeps the tags");
        assert_eq!(r.notes, "mis notas");
        assert!(r.pinned);
        assert_eq!(r.lang_override.as_deref(), Some("fr"));
        // The lists are those of the package, with the new ids.
        let l = game_lists::of_deck(&db2, &first_one.id).unwrap();
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].name, "Nueva");
        assert_eq!(l[0].commanders, vec![now.cards[1].id.clone()]);
        // The cover: that of the package, with the new id.
        assert_eq!(r.cover_card_id.as_deref(), Some(now.cards[1].id.as_str()));
        // There is still only one deck and its lineage.
        assert_eq!(decks::list(&db2).unwrap().len(), 1);
        assert_eq!(lineage::of(&db2, &first_one.id).unwrap().lineage, d.id);
        // And the history still hangs from the same id.
        let n: i64 = db2
            .conn()
            .unwrap()
            .query_row(
                "SELECT COUNT(*) FROM game_decks WHERE deck_id = ?1",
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
        let path = dir.path().join("a.tapdeck");
        export(&d, &path, &s, &db).unwrap();
        // A package with a time that the database rejects when setting the lineage (after saving
        // the new cards).
        let bytes = rewrite_manifest(&path, |v| {
            v["library"]["updatedAt"] = serde_json::json!(4242);
        });
        db.conn()
            .unwrap()
            .execute_batch(
                "CREATE TRIGGER rompe BEFORE UPDATE OF lineage ON deck_lineage
                 WHEN NEW.updated_at = 4242 BEGIN SELECT RAISE(ABORT, 'rompe'); END;",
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
            "the cards from before, with their ids"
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
        let path = dir.path().join("a.tapdeck");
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

    /// A deck with a linked custom card, a Scryfall one and its own back.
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

    /// A PNG with detail, more than big enough for `compact::png_to_jpeg` to change it.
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
        tapete_core::imaging::encode::png(&img).unwrap()
    }

    /// A deck with a custom card, another with transparency and the back.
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
        let original = dir.path().join("o.tapdeck");
        let optimized_path = dir.path().join("l.tapdeck");
        let b_original = export_with(&d, &original, &s, &db, Mode::Original).unwrap();
        let b_optimized = export_with(&d, &optimized_path, &s, &db, Mode::Optimized).unwrap();
        assert!(b_optimized < b_original, "{b_optimized} < {b_original}");
        assert!(
            estimated_size(&d, &s, &db, Mode::Optimized)
                < estimated_size(&d, &s, &db, Mode::Original)
        );
        // What is here stays the same: the same deck and the same images.
        assert_eq!(decks::open(&db, &d.id).unwrap(), d);
        for h in deck_blobs(&d) {
            assert!(s.locate(&db, &h).unwrap().is_some());
        }
        // The package says so, and the original does not.
        let r = read_summary(std::fs::File::open(&optimized_path).unwrap()).unwrap();
        assert!(r.optimized);
        assert!(
            !read_summary(std::fs::File::open(&original).unwrap())
                .unwrap()
                .optimized
        );
        // The same deck gives the same file: it can be sent again without there being new images.
        let again = dir.path().join("l2.tapdeck");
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
        // Its dimensions are the old ones: the framing does not change.
        assert_eq!(n.cards[0].front.as_ref().unwrap().width, 400);
        // The transparent one is still PNG, with its usual hash.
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
            assert!(s2.locate(&db2, &h).unwrap().is_some(), "{h} is missing");
        }
    }

    #[test]
    fn two_identical_pngs_become_one_jpeg() {
        use image::ImageEncoder;
        let (dir, db, s) = environment();
        let mut d = deck_to_optimize(&db, &s);
        // The same pixels in another PNG: another hash and the same JPEG.
        let img = tapete_core::imaging::decode::decode(&photo(1, 255)).unwrap();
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
        let path = dir.path().join("g.tapdeck");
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
        let path = dir.path().join("c.tapdeck");
        let e = export_to_file(
            &d,
            &path,
            &s,
            &db,
            Mode::Optimized,
            Format::Current,
            &|made, _| made == 0,
        )
        .unwrap_err();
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
        let full = dir.path().join("with.tapdeck");
        let without = dir.path().join("without.tapdeck");
        let b_with = export_with(&d, &full, &s, &db, Mode::Original).unwrap();
        let b_without = export_with(&d, &without, &s, &db, Mode::WithoutProxies).unwrap();
        assert!(b_without < b_with, "{b_without} < {b_with}");
        assert!(
            estimated_size(&d, &s, &db, Mode::WithoutProxies)
                < estimated_size(&d, &s, &db, Mode::Original)
        );

        // Receiving "originals only" a package with proxies: the custom one becomes its Scryfall
        // card, without an image, and its image is not saved.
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
            "the Scryfall one keeps its image"
        );
        let own = d.cards[0].front.as_ref().unwrap();
        assert!(s2.locate(&db2, &own.blob).unwrap().is_none());
        assert_eq!(
            tapete_core::share::pending(&n).len(),
            1,
            "an image is still to be downloaded"
        );
        // The deck's own back is replaced by the app one.
        assert_eq!(
            n.default_back.as_ref().unwrap().origin,
            ImageOrigin::Generated
        );

        // The package already written without proxies gives the same when imported normally.
        let (_d3, db3, s3) = environment();
        let m = import_from(&without, &s3, &db3, &ImportOptions::default());
        assert_eq!(m.cards[0].source, n.cards[0].source);
    }

    #[test]
    fn summary_reads_manifest_without_importing() {
        let (dir, db, s) = environment();
        let d = mixed_deck(&db, &s);
        let path = dir.path().join("a.tapdeck");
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
        // Without proxies, no longer.
        let without = dir.path().join("without.tapdeck");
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
