//! **The image store by hash.**
//!
//! Each image (from Scryfall or uploaded) is saved ONCE, with its SHA-256 as name: `blobs/<first 2
//! hex>/<sha256>.<ext>`. The decks reference it by the hash, so two decks with the same card
//! duplicate nothing.
//!
//! 🛑 It lives in `app_data_dir`, not in the cache: the decks depend on these images and the system
//! may empty the cache whenever it wants.

use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};

use rusqlite::OptionalExtension;
use serde::Serialize;
use sha2::{Digest, Sha256};
use tapete_core::imaging::probe::{probe, Kind, ProbeError};
use tapete_core::model::{FaceImage, ImageOrigin};
use ts_rs::TS;

use super::db::Db;
use crate::error::{AppError, AppResult, ErrorCode};

/// Maximum accepted side (a bigger image is almost certainly a mistake).
const MAX_SIDE: u32 = 12_000;
/// Images more recent than this are not deleted on cleanup: they may be from a download whose deck
/// has not been saved yet.
const GRACE_MS: i64 = 24 * 60 * 60 * 1000;
/// What is always left free on disk when bringing something from outside: a phone with no space at
/// all stops working, and the deck is not worth that much.
const DISK_RESERVE: u64 = 200 * 1024 * 1024;
/// `app_settings` key with the hash of the generic back.
pub(crate) const BACK_KEY: &str = "generic_back_blob";
/// The app's own generic back (original design, `scripts/generic-back.py`).
const GENERIC_BACK: &[u8] = include_bytes!("../../assets/generic-back.png");

pub struct BlobStore {
    root: PathBuf,
}

/// Is it a valid hash (64 lowercase hexadecimal characters)?
pub fn is_fingerprint(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn origin_to_text(o: ImageOrigin) -> &'static str {
    match o {
        ImageOrigin::ScryfallPng => "scryfallPng",
        ImageOrigin::ScryfallLarge => "scryfallLarge",
        ImageOrigin::Upload => "upload",
        ImageOrigin::Generated => "generated",
        ImageOrigin::Designed => "designed",
    }
}

fn origin_from_text(s: &str) -> ImageOrigin {
    match s {
        "scryfallPng" => ImageOrigin::ScryfallPng,
        "scryfallLarge" => ImageOrigin::ScryfallLarge,
        "generated" => ImageOrigin::Generated,
        "designed" => ImageOrigin::Designed,
        _ => ImageOrigin::Upload,
    }
}

impl From<ProbeError> for AppError {
    fn from(e: ProbeError) -> Self {
        match e {
            ProbeError::Unsupported => AppError::new(ErrorCode::Unsupported),
            ProbeError::Corrupt => AppError::new(ErrorCode::Image).with("reason", "corrupt"),
        }
    }
}

/// What a cleanup has freed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GcReport {
    pub removed: u32,
    #[ts(type = "number")]
    pub freed_bytes: u64,
}

/// Who uses an image.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BlobUses {
    pub decks: BTreeSet<String>,
    /// Something that is not a deck uses it (a collection, the table, the back…).
    pub others: bool,
}

/// What the database records about an image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlobRecord {
    pub ext: String,
    pub width: u32,
    pub height: u32,
    pub bytes: u64,
    pub origin: String,
}

/// What is left free on the disk of this path (`None` if it cannot be known).
pub fn free_space(path: &Path) -> Option<u64> {
    let actual = path.canonicalize().ok()?;
    let disks = sysinfo::Disks::new_with_refreshed_list();
    disks
        .list()
        .iter()
        .filter(|d| actual.starts_with(d.mount_point()))
        .max_by_key(|d| d.mount_point().as_os_str().len())
        .map(sysinfo::Disk::available_space)
}

/// Do these bytes fit on the disk of this path without leaving it on its last legs? If it cannot be
/// known, it is tried: running out of disk halfway is just another error.
pub fn has_space(path: &Path, bytes: u64) -> bool {
    free_space(path).is_none_or(|free| bytes.saturating_add(DISK_RESERVE) <= free)
}

#[cfg(test)]
#[test]
fn what_does_not_fit_on_disk_is_known() {
    let dir = tempfile::tempdir().unwrap();
    assert!(free_space(dir.path()).is_some_and(|l| l > 0));
    assert!(!has_space(dir.path(), u64::MAX));
    assert!(!has_space(dir.path(), u64::MAX / 2));
    // A path that does not exist blocks nothing: it is tried.
    assert!(has_space(&dir.path().join("no-existe"), 1));
    // A store that does not have a folder yet looks at the one above.
    assert!(!BlobStore::new(dir.path().join("blobs")).fits(u64::MAX));
}

impl BlobStore {
    pub fn new(root: PathBuf) -> BlobStore {
        BlobStore { root }
    }

    /// Do these bytes fit on the disk of the store?
    pub fn fits(&self, bytes: u64) -> bool {
        // The folder may not exist yet: the one above is looked at.
        let path = if self.root.exists() {
            self.root.as_path()
        } else {
            self.root.parent().unwrap_or(&self.root)
        };
        has_space(path, bytes)
    }

    pub fn path_of(&self, hash: &str, ext: &str) -> PathBuf {
        self.root
            .join(&hash[..2.min(hash.len())])
            .join(format!("{hash}.{ext}"))
    }

    /// Path and type of a known blob.
    pub fn locate(&self, db: &Db, hash: &str) -> AppResult<Option<(PathBuf, Kind)>> {
        if !is_fingerprint(hash) {
            return Ok(None);
        }
        let ext: Option<String> = db
            .conn()?
            .query_row("SELECT ext FROM blobs WHERE hash = ?1", [hash], |r| {
                r.get(0)
            })
            .optional()?;
        Ok(ext.and_then(|e| Kind::from_ext(&e).map(|k| (self.path_of(hash, &e), k))))
    }

    /// What is known about an image without reading it.
    pub fn blob_record(&self, db: &Db, hash: &str) -> AppResult<Option<BlobRecord>> {
        Ok(db
            .conn()?
            .query_row(
                "SELECT ext, width, height, bytes, origin FROM blobs WHERE hash = ?1",
                [hash],
                |r| {
                    Ok(BlobRecord {
                        ext: r.get(0)?,
                        width: r.get(1)?,
                        height: r.get(2)?,
                        bytes: r.get::<_, i64>(3)?.max(0) as u64,
                        origin: r.get(4)?,
                    })
                },
            )
            .optional()?)
    }

    /// Saves some bytes and returns their `FaceImage`. If they were already there, it does not
    /// write.
    pub fn put_bytes(&self, db: &Db, bytes: &[u8], origin: ImageOrigin) -> AppResult<FaceImage> {
        let info = probe(bytes)?;
        if info.width > MAX_SIDE || info.height > MAX_SIDE {
            return Err(AppError::new(ErrorCode::Image).with("reason", "too_large"));
        }
        let hash = hex(&Sha256::digest(bytes));
        let destination = self.path_of(&hash, info.kind.ext());
        if !destination.exists() {
            write_atomic(&destination, bytes)?;
        }
        db.conn()?.execute(
            "INSERT OR IGNORE INTO blobs (hash, ext, mime, width, height, bytes, origin, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            (
                &hash,
                info.kind.ext(),
                info.kind.mime(),
                info.width,
                info.height,
                bytes.len() as i64,
                origin_to_text(origin),
                super::now_ms(),
            ),
        )?;
        // If it already existed, it is returned with the origin with which it entered the first
        // time.
        let origin_value: String =
            db.conn()?
                .query_row("SELECT origin FROM blobs WHERE hash = ?1", [&hash], |r| {
                    r.get(0)
                })?;
        Ok(FaceImage {
            blob: hash,
            width: info.width,
            height: info.height,
            origin: origin_from_text(&origin_value),
        })
    }

    /// Copies the user's files into the store (it never links them: deleting the original cannot
    /// break a deck).
    pub fn import_files(&self, db: &Db, file_paths: &[PathBuf]) -> AppResult<Vec<FaceImage>> {
        file_paths
            .iter()
            .map(|r| {
                let bytes = std::fs::read(r)?;
                self.put_bytes(db, &bytes, ImageOrigin::Upload)
            })
            .collect()
    }

    /// The app's generic back, put into the store the first time.
    pub fn generic_back(&self, db: &Db) -> AppResult<FaceImage> {
        let img = self.put_bytes(db, GENERIC_BACK, ImageOrigin::Generated)?;
        super::settings::set(db, BACK_KEY, &img.blob)?;
        Ok(img)
    }

    /// Deletes the images nobody uses (no deck, nor the generic back) and that are more than 24 h
    /// old. `busy` = there is a resolution job in progress: nothing is touched.
    pub fn gc(&self, db: &Db, busy: bool) -> AppResult<GcReport> {
        if busy {
            return Err(AppError::new(ErrorCode::Busy));
        }
        let limit = super::now_ms() - GRACE_MS;
        let orphans: Vec<(String, String, i64)> = {
            let c = db.conn()?;
            let mut st = c.prepare(
                "SELECT hash, ext, bytes FROM blobs b
                 WHERE created_at < ?1
                   AND NOT EXISTS (SELECT 1 FROM deck_cards WHERE front_blob = b.hash OR back_blob = b.hash)
                   AND NOT EXISTS (SELECT 1 FROM decks WHERE default_back_blob = b.hash)
                   AND NOT EXISTS (SELECT 1 FROM blob_refs WHERE blob = b.hash)
                   AND NOT EXISTS (SELECT 1 FROM app_settings WHERE key = ?2 AND value = b.hash)",
            )?;
            let rows =
                st.query_map((limit, BACK_KEY), |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
            rows.collect::<Result<_, _>>()?
        };
        let mut report = GcReport {
            removed: 0,
            freed_bytes: 0,
        };
        for (hash, ext, bytes) in orphans {
            let path = self.path_of(&hash, &ext);
            match std::fs::remove_file(&path) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(e.into()),
            }
            db.conn()?
                .execute("DELETE FROM blobs WHERE hash = ?1", [&hash])?;
            report.removed += 1;
            report.freed_bytes += u64::try_from(bytes).unwrap_or(0);
        }
        Ok(report)
    }
}

impl BlobStore {
    /// Who uses this image (the same as `gc` looks at).
    pub fn uses(&self, db: &Db, hash: &str) -> AppResult<BlobUses> {
        let c = db.conn()?;
        let mut u = BlobUses::default();
        let mut st = c.prepare_cached(
            "SELECT deck_id FROM deck_cards WHERE front_blob = ?1 OR back_blob = ?1
             UNION SELECT id FROM decks WHERE default_back_blob = ?1
             UNION SELECT owner_id FROM blob_refs WHERE blob = ?1 AND owner_kind = 'deck'",
        )?;
        for d in st.query_map([hash], |r| r.get::<_, String>(0))? {
            u.decks.insert(d?);
        }
        u.others = c.query_row(
            "SELECT EXISTS(SELECT 1 FROM blob_refs WHERE blob = ?1 AND owner_kind <> 'deck')
                 OR EXISTS(SELECT 1 FROM app_settings WHERE key = ?2 AND value = ?1)",
            (hash, BACK_KEY),
            |r| r.get(0),
        )?;
        Ok(u)
    }

    /// Deletes these images if nobody uses them any more, without the 24 h wait of `gc`: the caller
    /// knows they have just stopped being needed.
    pub fn delete_unused(&self, db: &Db, hashes: &[&str]) -> AppResult<GcReport> {
        let mut report = GcReport {
            removed: 0,
            freed_bytes: 0,
        };
        for &hash in hashes {
            let u = self.uses(db, hash)?;
            if u.others || !u.decks.is_empty() {
                continue;
            }
            let Some(f) = self.blob_record(db, hash)? else {
                continue;
            };
            match std::fs::remove_file(self.path_of(hash, &f.ext)) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(e.into()),
            }
            db.conn()?
                .execute("DELETE FROM blobs WHERE hash = ?1", [hash])?;
            report.removed += 1;
            report.freed_bytes += f.bytes;
        }
        Ok(report)
    }
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(s, "{b:02x}");
    }
    s
}

/// The number of each write of this process: it names its temporary file.
static WRITES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Writes to a temporary file in the same folder and renames it: a cut halfway never leaves a half
/// file with the good name.
///
/// 🛑 The temporary file is **specific to each write** (process and number): the table preparation
/// writes in parallel, and two copies of the same card (basic lands, repeated tokens) or two decks
/// that share it write the same destination at once. With a fixed temporary file, one renamed it
/// and the other one was missing the file ("cannot write to disk").
pub fn write_atomic(destination: &Path, bytes: &[u8]) -> AppResult<()> {
    let dir = destination
        .parent()
        .ok_or_else(|| AppError::new(ErrorCode::Io).with("detail", "path without folder"))?;
    std::fs::create_dir_all(dir)?;
    let n = WRITES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = destination.with_extension(format!(
        "{}.{}-{n}.part",
        destination
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("bin"),
        std::process::id()
    ));
    let typed = (|| -> std::io::Result<()> {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        std::fs::rename(&tmp, destination)
    })();
    if let Err(e) = typed {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.into());
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn concurrent_writes_to_same_destination_succeed() {
        let dir = std::env::temp_dir().join(format!("tapete-escritura-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let destination = dir.join("carta.jpg");
        let threads: Vec<_> = (0..8)
            .map(|_| {
                let d = destination.clone();
                std::thread::spawn(move || {
                    for _ in 0..60 {
                        write_atomic(&d, b"contenido de la carta").unwrap();
                    }
                })
            })
            .collect();
        for h in threads {
            h.join().unwrap();
        }
        assert_eq!(
            std::fs::read(&destination).unwrap(),
            b"contenido de la carta"
        );
        // No temporary files are left.
        let leftovers = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.path().extension().is_some_and(|x| x == "part"))
            .count();
        assert_eq!(leftovers, 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A real (decodable) w×h PNG, for the tests.
    pub fn png(w: u32, h: u32, seed: u8) -> Vec<u8> {
        // Uncompressed PNG: IHDR + IDAT with zlib "stored" + IEND.
        fn crc(data: &[u8]) -> u32 {
            let mut c = 0xFFFF_FFFFu32;
            for &b in data {
                c ^= u32::from(b);
                for _ in 0..8 {
                    c = if c & 1 != 0 {
                        0xEDB8_8320 ^ (c >> 1)
                    } else {
                        c >> 1
                    };
                }
            }
            !c
        }
        fn chunk(v: &mut Vec<u8>, kind: &[u8], data: &[u8]) {
            v.extend_from_slice(&(data.len() as u32).to_be_bytes());
            let mut t = kind.to_vec();
            t.extend_from_slice(data);
            v.extend_from_slice(&t);
            v.extend_from_slice(&crc(&t).to_be_bytes());
        }
        let mut raw = Vec::new();
        for y in 0..h {
            raw.push(0);
            for x in 0..w {
                raw.extend_from_slice(&[seed, (x % 256) as u8, (y % 256) as u8]);
            }
        }
        let mut z = vec![0x78, 0x01];
        let mut a: u32 = 1;
        let mut b: u32 = 0;
        for &x in &raw {
            a = (a + u32::from(x)) % 65521;
            b = (b + a) % 65521;
        }
        for (i, block) in raw.chunks(65535).enumerate() {
            let last = (i + 1) * 65535 >= raw.len();
            z.push(u8::from(last));
            let n = block.len() as u16;
            z.extend_from_slice(&n.to_le_bytes());
            z.extend_from_slice(&(!n).to_le_bytes());
            z.extend_from_slice(block);
        }
        z.extend_from_slice(&((b << 16) | a).to_be_bytes());
        let mut v = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&w.to_be_bytes());
        ihdr.extend_from_slice(&h.to_be_bytes());
        ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
        chunk(&mut v, b"IHDR", &ihdr);
        chunk(&mut v, b"IDAT", &z);
        chunk(&mut v, b"IEND", &[]);
        v
    }

    fn test_store() -> (tempfile::TempDir, Db, BlobStore) {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::in_memory().unwrap();
        let s = BlobStore::new(dir.path().join("blobs"));
        (dir, db, s)
    }

    #[test]
    fn same_image_twice_is_one_file_and_row() {
        let (_d, db, s) = test_store();
        let a = s
            .put_bytes(&db, &png(4, 6, 1), ImageOrigin::Upload)
            .unwrap();
        let b = s
            .put_bytes(&db, &png(4, 6, 1), ImageOrigin::Upload)
            .unwrap();
        assert_eq!(a, b);
        assert!(is_fingerprint(&a.blob));
        assert_eq!((a.width, a.height), (4, 6));
        assert!(s.path_of(&a.blob, "png").exists());
        let n: i64 = db
            .conn()
            .unwrap()
            .query_row("SELECT COUNT(*) FROM blobs", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1);
    }

    #[test]
    fn text_is_rejected() {
        let (_d, db, s) = test_store();
        let e = s.put_bytes(&db, b"no soy una imagen", ImageOrigin::Upload);
        assert_eq!(e.unwrap_err().code, ErrorCode::Unsupported);
    }

    #[test]
    fn gc_only_removes_old_orphans() {
        let (_d, db, s) = test_store();
        let used_one = s
            .put_bytes(&db, &png(2, 2, 1), ImageOrigin::Upload)
            .unwrap();
        let orphan = s
            .put_bytes(&db, &png(2, 2, 2), ImageOrigin::Upload)
            .unwrap();
        let recent = s
            .put_bytes(&db, &png(2, 2, 3), ImageOrigin::Upload)
            .unwrap();
        let generic = s.generic_back(&db).unwrap();
        {
            let c = db.conn().unwrap();
            c.execute(
                "UPDATE blobs SET created_at = 0 WHERE hash IN (?1, ?2, ?3)",
                (&used_one.blob, &orphan.blob, &generic.blob),
            )
            .unwrap();
            c.execute(
                "INSERT INTO decks (id, name, settings_json, schema_version, created_at, updated_at) VALUES ('d', 'd', '{}', 1, 0, 0)",
                [],
            )
            .unwrap();
            c.execute(
                "INSERT INTO deck_cards (id, deck_id, position, front_blob, card_json) VALUES ('c', 'd', 0, ?1, '{}')",
                [&used_one.blob],
            )
            .unwrap();
        }
        assert_eq!(s.gc(&db, true).unwrap_err().code, ErrorCode::Busy);
        let r = s.gc(&db, false).unwrap();
        assert_eq!(r.removed, 1);
        assert!(!s.path_of(&orphan.blob, "png").exists());
        assert!(s.path_of(&used_one.blob, "png").exists());
        assert!(s.path_of(&recent.blob, "png").exists());
        assert!(s.path_of(&generic.blob, "png").exists());
    }

    #[test]
    fn generic_back_is_a_745_by_1040_png() {
        let (_d, db, s) = test_store();
        let r = s.generic_back(&db).unwrap();
        assert_eq!((r.width, r.height), (745, 1040));
        assert_eq!(r.origin, ImageOrigin::Generated);
    }
}
