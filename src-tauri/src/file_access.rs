//! **Files by path or by `content://`.** On Android the file dialogs do not give paths but
//! `content://` URIs (a permission granted by the system to that file, without folder or
//! extension). The commands that read or write what the person picks go through here, and on
//! desktop everything behaves exactly as before: a path is a path.
//!
//! - **Reading** a `content://`: it is copied to the cache and the work is done on that copy
//!   ([`read`]). A cloud provider may give a pipe without `Seek`, and the ZIP of the `.tapdeck`
//!   needs it. The copy is deleted when the [`LocalCopy`] is dropped.
//! - **Writing** a `content://`: it is written to the cache and copied to the destination
//!   ([`write`], [`write_bytes`]), because a `content://` cannot be renamed (`write_atomic`).
//! - **Name and format.** Without an extension in the URI, the name comes from Android
//!   (`DISPLAY_NAME`, via `android::uri_name`) or from the last segment of the URI; the commands
//!   that depend on the format (image, `.ttf`, `.txt`) take it from that name, not from the path.
//!
//! Opening a URI is done by `tauri-plugin-fs` (`app.fs().open(..)`, which gives a real
//! `std::fs::File` from the system descriptor), only from Rust and without `fs:` permissions in the
//! capabilities. To test it without Android, the logic goes against the [`FileAccess`] trait.

use std::fs::File;
use std::io::{Read, Write};
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::time::{Duration, SystemTime};

use tauri::{AppHandle, Manager};

use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;
use crate::store::blobs::write_atomic;

/// Cache folder where the copies and temporary files live.
const FOLDER: &str = "fichero";
/// Anything that has been in [`FOLDER`] longer than this is from an earlier session.
const MAX_LIFETIME: Duration = Duration::from_secs(24 * 60 * 60);

/// Is it an Android URI and not a path?
pub fn is_uri(path: &str) -> bool {
    path.starts_with("content://")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Read,
    /// Write truncating.
    Write,
}

/// How a URI is opened and what it is called. In the app Android does it; in the tests, a map to
/// local files.
pub trait FileAccess {
    fn open(&self, uri: &str, mode: Mode) -> std::io::Result<File>;
    fn name(&self, uri: &str) -> Option<String>;
}

struct AppAccess<'a>(&'a AppHandle);

impl FileAccess for AppAccess<'_> {
    fn open(&self, uri: &str, mode: Mode) -> std::io::Result<File> {
        use tauri_plugin_fs::{FilePath, FsExt, OpenOptions};
        let path = FilePath::from_str(uri).map_err(std::io::Error::other)?;
        let mut o = OpenOptions::new();
        match mode {
            Mode::Read => o.read(true),
            Mode::Write => o.read(false).write(true).truncate(true),
        };
        self.0.fs().open(path, o)
    }

    fn name(&self, uri: &str) -> Option<String> {
        crate::android::uri_name(self.0, uri)
    }
}

// ── Names ──────────────────────────────────────────────────────────────

/// A file name that can be created in any folder: without separators or control characters, and
/// neither empty nor `..`.
pub fn safe_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let clean = clean.trim().trim_matches('.').to_string();
    if clean.is_empty() {
        return "file".into();
    }
    // Not huge either: file systems stop at 255 bytes.
    clean.chars().take(120).collect()
}

fn percent_decode(text: &str) -> String {
    let b = text.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            let hex_pair = std::str::from_utf8(&b[i + 1..i + 3])
                .ok()
                .and_then(|h| u8::from_str_radix(h, 16).ok());
            if let Some(v) = hex_pair {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The last segment of a URI, already decoded: sometimes it is the name
/// (`…/document/primary%3ADownload%2Fdeck.tapdeck`), sometimes a number.
fn name_in_uri(uri: &str) -> Option<String> {
    let without_query = uri.split(['?', '#']).next()?;
    let last = percent_decode(without_query.rsplit('/').next()?);
    let name = last.rsplit(['/', ':']).next()?.to_string();
    (!name.is_empty()).then_some(name)
}

/// The name of what is going to be read or written: the given one, the Android one or that of the
/// URI, already sanitized.
fn name_of(access: &dyn FileAccess, path: &str, given: Option<&str>) -> String {
    let n = given
        .map(str::to_string)
        .or_else(|| access.name(path))
        .or_else(|| name_in_uri(path))
        .unwrap_or_default();
    safe_name(&n)
}

/// The extension (in lowercase) of a name.
pub fn extension(name: &str) -> Option<String> {
    let (base, ext) = name.rsplit_once('.')?;
    (!base.is_empty() && !ext.is_empty() && ext.len() <= 8).then(|| ext.to_ascii_lowercase())
}

/// The MIME type of a file by its extension (for sharing it).
pub fn mime_of(name: &str) -> &'static str {
    match extension(name).as_deref() {
        Some("pdf") => "application/pdf",
        Some("zip") => "application/zip",
        Some("txt") => "text/plain",
        Some("json") => "application/json",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("tif" | "tiff") => "image/tiff",
        Some("bmp") => "image/bmp",
        Some("apk") => "application/vnd.android.package-archive",
        // `.tapdeck` has no type of its own: it is a ZIP, but offering it as generic binary keeps
        // some apps from opening it or renaming it as ZIP.
        Some("tapdeck" | "pbdeck") => "application/octet-stream",
        _ => "application/octet-stream",
    }
}

/// The name that what is written to `path` will have: the Android one if it is a URI, that of the
/// path itself otherwise. For deciding the format of what is going to be written.
pub fn destination_name(app: &AppHandle, path: &str) -> Option<String> {
    destination_name_with(&AppAccess(app), path)
}

fn destination_name_with(access: &dyn FileAccess, path: &str) -> Option<String> {
    if is_uri(path) {
        access.name(path).or_else(|| name_in_uri(path))
    } else {
        Path::new(path)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
    }
}

// ── The cache ───────────────────────────────────────────────────────────

fn cache_folder(cache: &Path) -> PathBuf {
    cache.join(FOLDER)
}

/// The app cache (with the `TAPETE_PERFIL` profile, if there is one).
fn cache_of(app: &AppHandle) -> AppResult<PathBuf> {
    app.try_state::<AppState>()
        .map(|s| s.paths.cache.clone())
        .or_else(|| app.path().app_cache_dir().ok())
        .ok_or_else(|| AppError::new(ErrorCode::Io).with("detail", "no cache folder"))
}

/// Deletes what is left from earlier sessions (copies that were never dropped).
fn sweep(cache: &Path) {
    let Ok(entries) = std::fs::read_dir(cache_folder(cache)) else {
        return;
    };
    let now = SystemTime::now();
    for e in entries.flatten() {
        let old = e
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| now.duration_since(t).ok())
            .is_some_and(|d| d > MAX_LIFETIME);
        if old {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

/// A file that can be read as a path: the original (a path) or a copy in the cache (a URI), which
/// is deleted when dropped.
#[derive(Debug)]
pub struct LocalCopy {
    path: PathBuf,
    /// The temporary folder to delete; `None` if it is the original file.
    folder: Option<PathBuf>,
    /// The file name (the Android one if it was a URI).
    pub name: String,
}

impl LocalCopy {
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Is it a copy in the cache and not the person's file?
    pub fn is_copy(&self) -> bool {
        self.folder.is_some()
    }

    /// So that it is not deleted when dropped (the sweep will do it in time), and its path. For
    /// what another app has to read later.
    pub fn keep(mut self) -> PathBuf {
        self.folder = None;
        std::mem::take(&mut self.path)
    }
}

impl Deref for LocalCopy {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.path
    }
}

impl AsRef<Path> for LocalCopy {
    fn as_ref(&self) -> &Path {
        &self.path
    }
}

impl Drop for LocalCopy {
    fn drop(&mut self) {
        if let Some(c) = &self.folder {
            let _ = std::fs::remove_dir_all(c);
        }
    }
}

/// A new folder in the cache and the path of a file called `name` inside it.
fn temporary_in(cache: &Path, name: &str) -> AppResult<LocalCopy> {
    sweep(cache);
    let folder = cache_folder(cache).join(uuid::Uuid::new_v4().to_string());
    std::fs::create_dir_all(&folder)?;
    let name = safe_name(name);
    Ok(LocalCopy {
        path: folder.join(&name),
        folder: Some(folder),
        name,
    })
}

/// An empty file to be written in the cache (deleted when dropped).
pub fn temporary(app: &AppHandle, name: &str) -> AppResult<LocalCopy> {
    temporary_in(&cache_of(app)?, name)
}

// ── Reading ─────────────────────────────────────────────────────────────

/// Puts `path` within reach of `std::fs`: a path as it is, a URI copied to the cache. `name` sets
/// that of the copy (otherwise, the Android one).
pub fn read(app: &AppHandle, path: &str, name: Option<&str>) -> AppResult<LocalCopy> {
    read_with(&AppAccess(app), &cache_of(app)?, path, name)
}

fn read_with(
    access: &dyn FileAccess,
    cache: &Path,
    path: &str,
    name: Option<&str>,
) -> AppResult<LocalCopy> {
    if !is_uri(path) {
        let p = PathBuf::from(path);
        let name = p
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        return Ok(LocalCopy {
            path: p,
            folder: None,
            name,
        });
    }
    let name = name_of(access, path, name);
    let copy = temporary_in(cache, &name)?;
    let mut origin_value = access.open(path, Mode::Read).map_err(uri_io_error)?;
    let mut destination = File::create(copy.path())?;
    std::io::copy(&mut origin_value, &mut destination)?;
    destination.flush()?;
    Ok(copy)
}

/// The whole content of `path`. If it is a URI, up to `cap` bytes (more is an error).
pub fn read_bytes(app: &AppHandle, path: &str, cap: u64) -> AppResult<Vec<u8>> {
    read_bytes_with(&AppAccess(app), path, cap)
}

fn read_bytes_with(access: &dyn FileAccess, path: &str, cap: u64) -> AppResult<Vec<u8>> {
    // A path is read whole as always; the cap is for what the system provides.
    if !is_uri(path) {
        return Ok(std::fs::read(path)?);
    }
    let f = access.open(path, Mode::Read).map_err(uri_io_error)?;
    let mut bytes = Vec::new();
    f.take(cap.saturating_add(1)).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > cap {
        return Err(AppError::new(ErrorCode::InvalidInput).with("reason", "file_too_big"));
    }
    Ok(bytes)
}

fn uri_io_error(e: std::io::Error) -> AppError {
    tracing::warn!("could not open a content://: {e}");
    AppError::new(ErrorCode::Io).with("detail", e)
}

// ── Writing ─────────────────────────────────────────────────────────────

/// Writes to `path` whatever `f` does with a local path: the path itself if it is one, or a file in
/// the cache that is then copied to the URI. `name` is that of the temporary file (otherwise, that
/// of the URI): `f` can take the extension from it.
pub fn write<T>(
    app: &AppHandle,
    path: &str,
    name: Option<&str>,
    f: impl FnOnce(&Path) -> AppResult<T>,
) -> AppResult<T> {
    if !is_uri(path) {
        return f(Path::new(path));
    }
    write_with(&AppAccess(app), &cache_of(app)?, path, name, f)
}

fn write_with<T>(
    access: &dyn FileAccess,
    cache: &Path,
    path: &str,
    name: Option<&str>,
    f: impl FnOnce(&Path) -> AppResult<T>,
) -> AppResult<T> {
    if !is_uri(path) {
        return f(Path::new(path));
    }
    let tmp = temporary_in(cache, &name_of(access, path, name))?;
    let r = f(tmp.path())?;
    copy_to_with(access, path, tmp.path())?;
    Ok(r)
}

/// Writes `bytes` to `path` (a path: all at once, without leaving a half file).
pub fn write_bytes(app: &AppHandle, path: &str, bytes: &[u8]) -> AppResult<()> {
    write_bytes_with(&AppAccess(app), path, bytes)
}

fn write_bytes_with(access: &dyn FileAccess, path: &str, bytes: &[u8]) -> AppResult<()> {
    if !is_uri(path) {
        return write_atomic(Path::new(path), bytes);
    }
    let mut f = access.open(path, Mode::Write).map_err(uri_io_error)?;
    f.write_all(bytes)?;
    f.flush()?;
    Ok(())
}

/// Copies a local file to `path` (a path or a URI).
pub fn copy_to(app: &AppHandle, path: &str, origin_value: &Path) -> AppResult<()> {
    copy_to_with(&AppAccess(app), path, origin_value)
}

fn copy_to_with(access: &dyn FileAccess, path: &str, origin_value: &Path) -> AppResult<()> {
    if !is_uri(path) {
        // In chunks and to a provisional name: a large ZIP or PDF does not always fit in memory,
        // and no half file is left with the good name.
        let destination = Path::new(path);
        if let Some(dir) = destination.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = destination.with_extension(format!(
            "{}.{}.part",
            destination
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("bin"),
            std::process::id()
        ));
        let copied =
            std::fs::copy(origin_value, &tmp).and_then(|_| std::fs::rename(&tmp, destination));
        if let Err(e) = copied {
            let _ = std::fs::remove_file(&tmp);
            return Err(e.into());
        }
        return Ok(());
    }
    let mut inside = File::open(origin_value)?;
    let mut output = access.open(path, Mode::Write).map_err(uri_io_error)?;
    std::io::copy(&mut inside, &mut output)?;
    output.flush()?;
    Ok(())
}

// ── ZIP ─────────────────────────────────────────────────────────────────

fn from_zip(e: zip::result::ZipError) -> AppError {
    match e {
        zip::result::ZipError::Io(e) => e.into(),
        other => AppError::new(ErrorCode::Io).with("detail", other),
    }
}

fn walk(base: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) -> std::io::Result<()> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)?.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let p = e.path();
        if p.is_dir() {
            walk(base, &p, out)?;
        } else if let Ok(rel) = p.strip_prefix(base) {
            let name: Vec<_> = rel.iter().map(|c| c.to_string_lossy()).collect();
            out.push((name.join("/"), p));
        }
    }
    Ok(())
}

/// Puts into a ZIP the files of `folder` (with its subfolders, like `es/0001 - Sol Ring.png`).
/// Images and PDFs are already compressed: they are stored as they are. Returns how many files it
/// put in.
pub fn zip_folder(folder: &Path, zip: &Path) -> AppResult<u32> {
    let mut list = Vec::new();
    walk(folder, folder, &mut list)?;
    zip_list(&list, zip)
}

/// Puts these files into a ZIP with the name they carry inside.
pub fn zip_list(list: &[(String, PathBuf)], zip: &Path) -> AppResult<u32> {
    use zip::write::SimpleFileOptions;
    use zip::{CompressionMethod, ZipWriter};
    let mut z = ZipWriter::new(std::io::BufWriter::new(File::create(zip)?));
    let date = zip::DateTime::default();
    let stored = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Stored)
        .last_modified_time(date)
        .large_file(true);
    let deflate = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .last_modified_time(date);
    for (name, path) in list {
        let already_compressed = matches!(
            extension(name).as_deref(),
            Some("pdf" | "png" | "jpg" | "jpeg" | "webp" | "zip")
        );
        z.start_file(name, if already_compressed { stored } else { deflate })
            .map_err(from_zip)?;
        let mut f = File::open(path)?;
        std::io::copy(&mut f, &mut z)?;
    }
    z.finish().map_err(from_zip)?.flush()?;
    Ok(list.len() as u32)
}

// ── Sharing ─────────────────────────────────────────────────────────────

/// Makes the file `path` (a URI or a file in the app cache) available to another app: leaves it in
/// the cache, where the `FileProvider` exposes it, and returns the path and the MIME type. The copy
/// stays until the sweep deletes it (Android reads it when the other app wants to).
///
/// 🛑 A path outside the cache is rejected (`InvalidInput`): the frontend cannot ask for the
/// database, the node key or anything in `app_data_dir` to be shared. What the app exports for
/// sharing is written to the cache first (`file_temp`) and what the person picks arrives as a URI.
pub fn for_sharing(app: &AppHandle, path: &str) -> AppResult<(PathBuf, &'static str)> {
    for_sharing_with(&AppAccess(app), &cache_of(app)?, path)
}

fn for_sharing_with(
    access: &dyn FileAccess,
    cache: &Path,
    path: &str,
) -> AppResult<(PathBuf, &'static str)> {
    let in_cache = cache_folder(cache);
    let origin_value = Path::new(path);
    // Without `..` or links that lead out of the cache.
    let inside = |from: &Path| -> bool {
        match (origin_value.canonicalize(), from.canonicalize()) {
            (Ok(o), Ok(d)) => o.starts_with(d),
            _ => false,
        }
    };
    let (file_path, name) = if is_uri(path) {
        // This copy is not deleted when finished: the other app has not read it yet.
        let copy = read_with(access, cache, path, None)?;
        let name = copy.name.clone();
        (copy.keep(), name)
    } else if !origin_value.is_file() {
        return Err(AppError::new(ErrorCode::NotFound).with("reason", "share"));
    } else if !inside(cache) {
        return Err(AppError::new(ErrorCode::InvalidInput).with("reason", "share_outside"));
    } else if inside(&in_cache) {
        let name = origin_value
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        (origin_value.to_path_buf(), name)
    } else {
        // From another cache folder: it is copied to the sharing one.
        let name = origin_value
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let copy = temporary_in(cache, &name)?;
        std::fs::copy(origin_value, copy.path())?;
        let name = copy.name.clone();
        (copy.keep(), name)
    };
    let kind = mime_of(&name);
    Ok((file_path, kind))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// A fake "Android": every URI is a local file.
    struct Fake {
        files: HashMap<String, PathBuf>,
        names: HashMap<String, String>,
    }

    impl FileAccess for Fake {
        fn open(&self, uri: &str, mode: Mode) -> std::io::Result<File> {
            let p = self
                .files
                .get(uri)
                .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::NotFound))?;
            match mode {
                Mode::Read => File::open(p),
                Mode::Write => std::fs::OpenOptions::new()
                    .write(true)
                    .create(true)
                    .truncate(true)
                    .open(p),
            }
        }
        fn name(&self, uri: &str) -> Option<String> {
            self.names.get(uri).cloned()
        }
    }

    fn set_up() -> (tempfile::TempDir, Fake, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join("cache");
        std::fs::create_dir_all(&cache).unwrap();
        let f = Fake {
            files: HashMap::new(),
            names: HashMap::new(),
        };
        (dir, f, cache)
    }

    const URI: &str = "content://com.android.providers.downloads.documents/document/msf%3A1234";

    #[test]
    fn only_content_is_a_uri() {
        assert!(is_uri(URI));
        assert!(!is_uri("/home/x/deck.tapdeck"));
        assert!(!is_uri("C:\\deck.tapdeck"));
        assert!(!is_uri("file:///x"));
    }

    #[test]
    fn safe_names_and_extensions() {
        assert_eq!(safe_name("a/b\\c:d.pdf"), "a_b_c_d.pdf");
        assert_eq!(safe_name(".."), "file");
        assert_eq!(safe_name("   "), "file");
        assert_eq!(extension("Deck.TAPDECK").as_deref(), Some("tapdeck"));
        assert_eq!(extension("plain"), None);
        assert_eq!(extension(".hidden"), None);
        assert_eq!(mime_of("x.pdf"), "application/pdf");
        assert_eq!(mime_of("x.tapdeck"), "application/octet-stream");
        assert_eq!(
            name_in_uri("content://p/document/primary%3ADownload%2Fmi%20deck.tapdeck").as_deref(),
            Some("mi deck.tapdeck")
        );
        assert_eq!(name_in_uri(URI).as_deref(), Some("1234"));
        // A loose `%` at the end breaks nothing.
        assert_eq!(percent_decode("100%"), "100%");
        assert_eq!(percent_decode("a%2"), "a%2");
    }

    #[test]
    fn a_path_is_read_as_is_and_kept() {
        let (dir, f, cache) = set_up();
        let p = dir.path().join("deck.tapdeck");
        std::fs::write(&p, b"hola").unwrap();
        let c = read_with(&f, &cache, p.to_str().unwrap(), None).unwrap();
        assert_eq!(c.path(), p);
        assert_eq!(c.name, "deck.tapdeck");
        assert!(!c.is_copy());
        drop(c);
        assert!(p.exists());
    }

    #[test]
    fn a_uri_is_cached_with_its_name_and_removed_on_drop() {
        let (dir, mut f, cache) = set_up();
        let origin_value = dir.path().join("origen.bin");
        std::fs::write(&origin_value, b"contenido").unwrap();
        f.files.insert(URI.into(), origin_value.clone());
        f.names.insert(URI.into(), "Mi deck.tapdeck".into());
        let c = read_with(&f, &cache, URI, None).unwrap();
        assert!(c.is_copy());
        assert_eq!(c.name, "Mi deck.tapdeck");
        assert!(c.path().starts_with(cache.join(FOLDER)));
        assert_eq!(std::fs::read(c.path()).unwrap(), b"contenido");
        let folder = c.path().parent().unwrap().to_path_buf();
        drop(c);
        assert!(!folder.exists());
        assert!(origin_value.exists(), "the original is not touched");
        // With a given name, that one rules.
        let c = read_with(&f, &cache, URI, Some("otra.ttf")).unwrap();
        assert_eq!(c.name, "otra.ttf");
    }

    #[test]
    fn without_android_name_uses_uri_name_or_fallback() {
        let (dir, mut f, cache) = set_up();
        let origin_value = dir.path().join("o");
        std::fs::write(&origin_value, b"x").unwrap();
        let uri = "content://p/document/primary%3ADownload%2Fcarta.webp";
        f.files.insert(uri.into(), origin_value);
        assert_eq!(read_with(&f, &cache, uri, None).unwrap().name, "carta.webp");
        assert_eq!(
            destination_name_with(&f, uri).as_deref(),
            Some("carta.webp")
        );
        assert_eq!(
            destination_name_with(&f, "/x/y/carta.png").as_deref(),
            Some("carta.png")
        );
        // A URI that does not open gives a disk error, not a panic.
        let e = read_with(&f, &cache, "content://nada/1", None).unwrap_err();
        assert_eq!(e.code, ErrorCode::Io);
    }

    #[test]
    fn read_bytes_respects_cap() {
        let (dir, mut f, _cache) = set_up();
        let origin_value = dir.path().join("o");
        std::fs::write(&origin_value, vec![1u8; 100]).unwrap();
        f.files.insert(URI.into(), origin_value.clone());
        assert_eq!(read_bytes_with(&f, URI, 100).unwrap().len(), 100);
        let e = read_bytes_with(&f, URI, 99).unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidInput);
        assert_eq!(
            read_bytes_with(&f, origin_value.to_str().unwrap(), 100)
                .unwrap()
                .len(),
            100
        );
    }

    #[test]
    fn write_bytes_is_atomic_for_paths_and_truncates_uris() {
        let (dir, mut f, _cache) = set_up();
        let path = dir.path().join("sub/lista.txt");
        write_bytes_with(&f, path.to_str().unwrap(), b"uno").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"uno");
        // To a URI: it overwrites it whole, leaving no tail of the earlier content.
        let destination = dir.path().join("destino");
        std::fs::write(&destination, b"contenido viejo muy largo").unwrap();
        f.files.insert(URI.into(), destination.clone());
        write_bytes_with(&f, URI, b"nuevo").unwrap();
        assert_eq!(std::fs::read(&destination).unwrap(), b"nuevo");
    }

    #[test]
    fn write_goes_direct_for_paths_and_via_cache_for_uris() {
        let (dir, mut f, cache) = set_up();
        let path = dir.path().join("d.tapdeck");
        let r = write_with(&f, &cache, path.to_str().unwrap(), None, |p| {
            assert_eq!(p, path);
            std::fs::write(p, b"A")?;
            Ok(7u64)
        })
        .unwrap();
        assert_eq!(r, 7);
        assert_eq!(std::fs::read(&path).unwrap(), b"A");

        let destination = dir.path().join("fuera");
        f.files.insert(URI.into(), destination.clone());
        f.names.insert(URI.into(), "deck.tapdeck".into());
        let mut seen = None;
        write_with(&f, &cache, URI, None, |p| {
            seen = Some(p.to_path_buf());
            assert_eq!(p.file_name().unwrap(), "deck.tapdeck");
            assert!(p.starts_with(cache.join(FOLDER)));
            std::fs::write(p, b"B")?;
            Ok(())
        })
        .unwrap();
        assert_eq!(std::fs::read(&destination).unwrap(), b"B");
        // The temporary file is gone.
        assert!(!seen.unwrap().exists());
        // If `f` fails, nothing is written to the destination.
        std::fs::write(&destination, b"intacto").unwrap();
        let e = write_with(&f, &cache, URI, None, |_| -> AppResult<()> {
            Err(AppError::new(ErrorCode::Pdf))
        })
        .unwrap_err();
        assert_eq!(e.code, ErrorCode::Pdf);
        assert_eq!(std::fs::read(&destination).unwrap(), b"intacto");
    }

    #[test]
    fn zip_has_per_language_folders() {
        let dir = tempfile::tempdir().unwrap();
        let png = dir.path().join("png");
        std::fs::create_dir_all(png.join("es")).unwrap();
        std::fs::create_dir_all(png.join("en")).unwrap();
        std::fs::write(png.join("es/0001 - Sol Ring.png"), b"es").unwrap();
        std::fs::write(png.join("en/0001 - Sol Ring.png"), b"en").unwrap();
        let z = dir.path().join("output.zip");
        assert_eq!(zip_folder(&png, &z).unwrap(), 2);
        let mut a = zip::ZipArchive::new(File::open(&z).unwrap()).unwrap();
        let mut names: Vec<_> = (0..a.len())
            .map(|i| a.by_index(i).unwrap().name().unwrap().to_string())
            .collect();
        names.sort();
        assert_eq!(
            names,
            vec!["en/0001 - Sol Ring.png", "es/0001 - Sol Ring.png"]
        );
        let mut s = String::new();
        a.by_name("es/0001 - Sol Ring.png")
            .unwrap()
            .read_to_string(&mut s)
            .unwrap();
        assert_eq!(s, "es");
    }

    #[test]
    fn sharing_leaves_file_in_cache_with_type() {
        let (dir, mut f, cache) = set_up();
        // One from another cache folder is copied to the sharing one.
        std::fs::create_dir_all(cache.join("renders")).unwrap();
        let p = cache.join("renders").join("deck.pdf");
        std::fs::write(&p, b"%PDF").unwrap();
        let (c, kind) = for_sharing_with(&f, &cache, p.to_str().unwrap()).unwrap();
        assert!(c.starts_with(cache.join(FOLDER)));
        assert_eq!(kind, "application/pdf");
        assert_eq!(std::fs::read(&c).unwrap(), b"%PDF");
        // One already in the cache is shared where it is.
        let (c2, _) = for_sharing_with(&f, &cache, c.to_str().unwrap()).unwrap();
        assert_eq!(c2, c);
        // A URI is copied and the copy survives (the other app has not read it yet).
        let origin_value = dir.path().join("o");
        std::fs::write(&origin_value, b"zip").unwrap();
        f.files.insert(URI.into(), origin_value);
        f.names.insert(URI.into(), "png.zip".into());
        let (c3, kind3) = for_sharing_with(&f, &cache, URI).unwrap();
        assert_eq!(kind3, "application/zip");
        assert!(c3.exists());
        // What does not exist is not shared.
        let e = for_sharing_with(&f, &cache, "/no/existe.pdf").unwrap_err();
        assert_eq!(e.code, ErrorCode::NotFound);
    }

    #[test]
    fn sharing_takes_nothing_outside_cache() {
        let (dir, f, cache) = set_up();
        // What belongs to the app (the database, the node key) or to the person: no.
        let data = dir.path().join("data").join("identity");
        std::fs::create_dir_all(&data).unwrap();
        let key = data.join("key");
        std::fs::write(&key, b"secreto").unwrap();
        let e = for_sharing_with(&f, &cache, key.to_str().unwrap()).unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidInput);
        // Not with `..` from the cache either.
        std::fs::create_dir_all(cache.join(FOLDER)).unwrap();
        let detour = cache
            .join(FOLDER)
            .join("..")
            .join("..")
            .join("data")
            .join("identity")
            .join("key");
        let e = for_sharing_with(&f, &cache, detour.to_str().unwrap()).unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidInput);
        // Nor through a link inside the cache that points outside.
        #[cfg(unix)]
        {
            let link = cache.join(FOLDER).join("enlace");
            std::os::unix::fs::symlink(&key, &link).unwrap();
            let e = for_sharing_with(&f, &cache, link.to_str().unwrap()).unwrap_err();
            assert_eq!(e.code, ErrorCode::InvalidInput);
        }
        assert!(std::fs::read_dir(cache.join(FOLDER)).unwrap().count() <= 1);
    }

    #[test]
    fn sweep_only_deletes_old_files() {
        let (_dir, _f, cache) = set_up();
        let fresh_card = temporary_in(&cache, "a.txt").unwrap();
        let old_one = cache_folder(&cache).join("vieja");
        std::fs::create_dir_all(&old_one).unwrap();
        let two_days_ago = SystemTime::now() - Duration::from_secs(2 * 24 * 3600);
        File::open(&old_one)
            .unwrap()
            .set_modified(two_days_ago)
            .unwrap();
        sweep(&cache);
        assert!(!old_one.exists());
        assert!(fresh_card.path().parent().unwrap().exists());
    }
}
