//! **Ficheros por ruta o por `content://`.** En Android los diálogos de
//! ficheros no dan rutas sino URI `content://` (un permiso concedido por el
//! sistema a ese fichero, sin carpeta ni extensión). Los comandos que leen o
//! escriben lo que elige la persona pasan por aquí, y en escritorio todo se
//! comporta exactamente como antes: una ruta es una ruta.
//!
//! - **Leer** un `content://`: se copia a la caché y se trabaja con esa copia
//!   ([`leer`]). Un proveedor en la nube puede dar una tubería sin `Seek`, y el
//!   ZIP del `.pbdeck` lo necesita. La copia se borra al soltar la [`Copia`].
//! - **Escribir** un `content://`: se escribe en la caché y se copia al destino
//!   ([`escribir`], [`escribir_bytes`]), porque un `content://` no se puede
//!   renombrar (`escribir_atomico`).
//! - **Nombre y formato.** Sin extensión en la URI, el nombre sale de Android
//!   (`DISPLAY_NAME`, vía `android::nombre_de_uri`) o del último trozo de la
//!   URI; los comandos que dependen del formato (imagen, `.ttf`, `.txt`) lo
//!   sacan de ese nombre, no de la ruta.
//!
//! La apertura de una URI es de `tauri-plugin-fs` (`app.fs().open(..)`, que
//! da un `std::fs::File` de verdad desde el descriptor del sistema), solo
//! desde Rust y sin permisos `fs:` en las capacidades. Para probarlo sin
//! Android, la lógica va contra el trait [`Acceso`].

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

/// Carpeta de la caché donde viven las copias y los temporales.
const FOLDER: &str = "fichero";
/// Lo que lleve más tiempo que esto en [`CARPETA`] es de una sesión anterior.
const MAX_LIFETIME: Duration = Duration::from_secs(24 * 60 * 60);

/// ¿Es una URI de Android y no una ruta?
pub fn is_uri(path: &str) -> bool {
    path.starts_with("content://")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Read,
    /// Escribir truncando.
    Write,
}

/// Cómo se abre una URI y cómo se llama. En la app lo hace Android; en los
/// tests, un mapa a ficheros locales.
pub trait Acceso {
    fn open(&self, uri: &str, mode: Mode) -> std::io::Result<File>;
    fn name(&self, uri: &str) -> Option<String>;
}

struct AppAccess<'a>(&'a AppHandle);

impl Acceso for AppAccess<'_> {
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

// ── Nombres ──────────────────────────────────────────────────────────────

/// Un nombre de fichero que se puede crear en cualquier carpeta: sin
/// separadores ni caracteres de control, y sin ser vacío ni `..`.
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
        return "archivo".into();
    }
    // Tampoco enorme: los sistemas de ficheros paran en 255 bytes.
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

/// El último trozo de una URI, ya decodificado: a veces es el nombre
/// (`…/document/primary%3ADownload%2Fdeck.pbdeck`), a veces un número.
fn name_in_uri(uri: &str) -> Option<String> {
    let without_query = uri.split(['?', '#']).next()?;
    let last = percent_decode(without_query.rsplit('/').next()?);
    let name = last.rsplit(['/', ':']).next()?.to_string();
    (!name.is_empty()).then_some(name)
}

/// El nombre de lo que se va a leer o escribir: el que se da, el de Android o
/// el de la URI, ya saneado.
fn name_of(access: &dyn Acceso, path: &str, given: Option<&str>) -> String {
    let n = given
        .map(str::to_string)
        .or_else(|| access.name(path))
        .or_else(|| name_in_uri(path))
        .unwrap_or_default();
    safe_name(&n)
}

/// La extensión (en minúsculas) de un nombre.
pub fn extension(name: &str) -> Option<String> {
    let (base, ext) = name.rsplit_once('.')?;
    (!base.is_empty() && !ext.is_empty() && ext.len() <= 8).then(|| ext.to_ascii_lowercase())
}

/// El tipo MIME de un fichero por su extensión (para compartirlo).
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
        // `.pbdeck` no tiene tipo propio: es un ZIP, pero ofrecerlo como binario
        // genérico evita que algunas apps lo abran o lo renombren como ZIP.
        Some("pbdeck") => "application/octet-stream",
        _ => "application/octet-stream",
    }
}

/// El nombre que tendrá lo que se escriba en `ruta`: el de Android si es una
/// URI, el de la propia ruta si no. Para decidir el formato de lo que se va a
/// escribir.
pub fn destination_name(app: &AppHandle, path: &str) -> Option<String> {
    destination_name_with(&AppAccess(app), path)
}

fn destination_name_with(access: &dyn Acceso, path: &str) -> Option<String> {
    if is_uri(path) {
        access.name(path).or_else(|| name_in_uri(path))
    } else {
        Path::new(path)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
    }
}

// ── La caché ────────────────────────────────────────────────────────────

fn cache_folder(cache: &Path) -> PathBuf {
    cache.join(FOLDER)
}

/// La caché de la app (con el perfil de `PB_PERFIL`, si lo hay).
fn cache_of(app: &AppHandle) -> AppResult<PathBuf> {
    app.try_state::<AppState>()
        .map(|s| s.paths.cache.clone())
        .or_else(|| app.path().app_cache_dir().ok())
        .ok_or_else(|| AppError::new(ErrorCode::Io).with("detalle", "sin carpeta de caché"))
}

/// Borra lo de sesiones anteriores (copias que no se llegaron a soltar).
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

/// Un fichero que se puede leer como ruta: el original (una ruta) o una copia
/// en la caché (una URI), que se borra al soltarla.
#[derive(Debug)]
pub struct LocalCopy {
    path: PathBuf,
    /// La carpeta temporal a borrar; `None` si es el fichero original.
    folder: Option<PathBuf>,
    /// El nombre del fichero (el de Android si era una URI).
    pub name: String,
}

impl LocalCopy {
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// ¿Es una copia en la caché y no el fichero de la persona?
    pub fn is_copy(&self) -> bool {
        self.folder.is_some()
    }

    /// Que no se borre al soltarla (el barrido lo hará con el tiempo) y su
    /// camino. Para lo que otra app tiene que leer después.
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

/// Una carpeta nueva en la caché y el camino de un fichero llamado `nombre`
/// dentro de ella.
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

/// Un fichero vacío por escribir en la caché (se borra al soltarlo).
pub fn temporary(app: &AppHandle, name: &str) -> AppResult<LocalCopy> {
    temporary_in(&cache_of(app)?, name)
}

// ── Leer ────────────────────────────────────────────────────────────────

/// Pone `ruta` al alcance de `std::fs`: una ruta tal cual, una URI copiada a
/// la caché. `nombre` fija el de la copia (si no, el de Android).
pub fn read(app: &AppHandle, path: &str, name: Option<&str>) -> AppResult<LocalCopy> {
    read_with(&AppAccess(app), &cache_of(app)?, path, name)
}

fn read_with(
    access: &dyn Acceso,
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

/// El contenido entero de `ruta`. Si es una URI, hasta `tope` bytes (más es
/// un error).
pub fn read_bytes(app: &AppHandle, path: &str, cap: u64) -> AppResult<Vec<u8>> {
    read_bytes_with(&AppAccess(app), path, cap)
}

fn read_bytes_with(access: &dyn Acceso, path: &str, cap: u64) -> AppResult<Vec<u8>> {
    // Una ruta se lee entera como siempre; el tope es para lo que da el sistema.
    if !is_uri(path) {
        return Ok(std::fs::read(path)?);
    }
    let f = access.open(path, Mode::Read).map_err(uri_io_error)?;
    let mut bytes = Vec::new();
    f.take(cap.saturating_add(1)).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > cap {
        return Err(AppError::new(ErrorCode::InvalidInput).with("motivo", "fichero_grande"));
    }
    Ok(bytes)
}

fn uri_io_error(e: std::io::Error) -> AppError {
    tracing::warn!("no se pudo abrir un content://: {e}");
    AppError::new(ErrorCode::Io).with("detalle", e)
}

// ── Escribir ────────────────────────────────────────────────────────────

/// Escribe en `ruta` lo que haga `f` con un camino local: la propia ruta si lo
/// es, o un fichero de la caché que luego se copia a la URI. `nombre` es el
/// del fichero temporal (si no, el de la URI): `f` puede sacar de él la
/// extensión.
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
    access: &dyn Acceso,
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

/// Escribe `bytes` en `ruta` (una ruta: de una vez, sin dejar medio fichero).
pub fn write_bytes(app: &AppHandle, path: &str, bytes: &[u8]) -> AppResult<()> {
    write_bytes_with(&AppAccess(app), path, bytes)
}

fn write_bytes_with(access: &dyn Acceso, path: &str, bytes: &[u8]) -> AppResult<()> {
    if !is_uri(path) {
        return write_atomic(Path::new(path), bytes);
    }
    let mut f = access.open(path, Mode::Write).map_err(uri_io_error)?;
    f.write_all(bytes)?;
    f.flush()?;
    Ok(())
}

/// Copia un fichero local a `ruta` (una ruta o una URI).
pub fn copy_to(app: &AppHandle, path: &str, origin_value: &Path) -> AppResult<()> {
    copy_to_with(&AppAccess(app), path, origin_value)
}

fn copy_to_with(access: &dyn Acceso, path: &str, origin_value: &Path) -> AppResult<()> {
    if !is_uri(path) {
        // A trozos y a un nombre provisional: un ZIP o un PDF grande no cabe
        // siempre en memoria, y no se deja medio fichero con el nombre bueno.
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
        other => AppError::new(ErrorCode::Io).with("detalle", other),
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

/// Mete en un ZIP los ficheros de `carpeta` (con sus subcarpetas, como
/// `es/0001 - Sol Ring.png`). Las imágenes y los PDF ya van comprimidos: se
/// guardan tal cual. Devuelve cuántos ficheros metió.
pub fn zip_folder(folder: &Path, zip: &Path) -> AppResult<u32> {
    let mut list = Vec::new();
    walk(folder, folder, &mut list)?;
    zip_list(&list, zip)
}

/// Mete en un ZIP estos ficheros con el nombre que lleven dentro.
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

// ── Compartir ───────────────────────────────────────────────────────────

/// Pone a disposición de otra app el fichero `ruta` (una URI o un fichero de
/// la caché de la app): lo deja en la caché, donde el `FileProvider` lo
/// expone, y devuelve el camino y el tipo MIME. La copia se queda hasta que el
/// barrido la borre (Android la lee cuando la otra app quiere).
///
/// 🛑 Una ruta fuera de la caché se rechaza (`InvalidInput`): la pantalla no
/// puede pedir que se comparta la base de datos, la clave del nodo ni nada de
/// `app_data_dir`. Lo que exporta la app para compartir se escribe antes en la
/// caché (`fichero_temporal`) y lo que elige la persona llega como URI.
pub fn for_sharing(app: &AppHandle, path: &str) -> AppResult<(PathBuf, &'static str)> {
    for_sharing_with(&AppAccess(app), &cache_of(app)?, path)
}

fn for_sharing_with(
    access: &dyn Acceso,
    cache: &Path,
    path: &str,
) -> AppResult<(PathBuf, &'static str)> {
    let in_cache = cache_folder(cache);
    let origin_value = Path::new(path);
    // Sin `..` ni enlaces que saquen de la caché.
    let inside = |from: &Path| -> bool {
        match (origin_value.canonicalize(), from.canonicalize()) {
            (Ok(o), Ok(d)) => o.starts_with(d),
            _ => false,
        }
    };
    let (file_path, name) = if is_uri(path) {
        // Esta copia no se borra al terminar: la otra app aún no la ha leído.
        let copy = read_with(access, cache, path, None)?;
        let name = copy.name.clone();
        (copy.keep(), name)
    } else if !origin_value.is_file() {
        return Err(AppError::new(ErrorCode::NotFound).with("motivo", "compartir"));
    } else if !inside(cache) {
        return Err(AppError::new(ErrorCode::InvalidInput).with("motivo", "compartir_fuera"));
    } else if inside(&in_cache) {
        let name = origin_value
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        (origin_value.to_path_buf(), name)
    } else {
        // De otra carpeta de la caché: se copia a la de compartir.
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

    /// Un «Android» de mentira: cada URI es un fichero local.
    struct Fake {
        files: HashMap<String, PathBuf>,
        names: HashMap<String, String>,
    }

    impl Acceso for Fake {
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
        assert!(!is_uri("/home/x/deck.pbdeck"));
        assert!(!is_uri("C:\\deck.pbdeck"));
        assert!(!is_uri("file:///x"));
    }

    #[test]
    fn safe_names_and_extensions() {
        assert_eq!(safe_name("a/b\\c:d.pdf"), "a_b_c_d.pdf");
        assert_eq!(safe_name(".."), "archivo");
        assert_eq!(safe_name("   "), "archivo");
        assert_eq!(extension("Deck.PBDECK").as_deref(), Some("pbdeck"));
        assert_eq!(extension("sin"), None);
        assert_eq!(extension(".oculto"), None);
        assert_eq!(mime_of("x.pdf"), "application/pdf");
        assert_eq!(mime_of("x.pbdeck"), "application/octet-stream");
        assert_eq!(
            name_in_uri("content://p/document/primary%3ADownload%2Fmi%20deck.pbdeck").as_deref(),
            Some("mi deck.pbdeck")
        );
        assert_eq!(name_in_uri(URI).as_deref(), Some("1234"));
        // Un `%` suelto al final no rompe nada.
        assert_eq!(percent_decode("100%"), "100%");
        assert_eq!(percent_decode("a%2"), "a%2");
    }

    #[test]
    fn a_path_is_read_as_is_and_kept() {
        let (dir, f, cache) = set_up();
        let p = dir.path().join("deck.pbdeck");
        std::fs::write(&p, b"hola").unwrap();
        let c = read_with(&f, &cache, p.to_str().unwrap(), None).unwrap();
        assert_eq!(c.path(), p);
        assert_eq!(c.name, "deck.pbdeck");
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
        f.names.insert(URI.into(), "Mi deck.pbdeck".into());
        let c = read_with(&f, &cache, URI, None).unwrap();
        assert!(c.is_copy());
        assert_eq!(c.name, "Mi deck.pbdeck");
        assert!(c.path().starts_with(cache.join(FOLDER)));
        assert_eq!(std::fs::read(c.path()).unwrap(), b"contenido");
        let folder = c.path().parent().unwrap().to_path_buf();
        drop(c);
        assert!(!folder.exists());
        assert!(origin_value.exists(), "el original no se toca");
        // Con nombre dado manda ese.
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
        // Una URI que no abre da un error de disco, no un pánico.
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
        // A una URI: sobrescribe entero, no deja cola del contenido anterior.
        let destination = dir.path().join("destino");
        std::fs::write(&destination, b"contenido viejo muy largo").unwrap();
        f.files.insert(URI.into(), destination.clone());
        write_bytes_with(&f, URI, b"nuevo").unwrap();
        assert_eq!(std::fs::read(&destination).unwrap(), b"nuevo");
    }

    #[test]
    fn write_goes_direct_for_paths_and_via_cache_for_uris() {
        let (dir, mut f, cache) = set_up();
        let path = dir.path().join("d.pbdeck");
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
        f.names.insert(URI.into(), "deck.pbdeck".into());
        let mut seen = None;
        write_with(&f, &cache, URI, None, |p| {
            seen = Some(p.to_path_buf());
            assert_eq!(p.file_name().unwrap(), "deck.pbdeck");
            assert!(p.starts_with(cache.join(FOLDER)));
            std::fs::write(p, b"B")?;
            Ok(())
        })
        .unwrap();
        assert_eq!(std::fs::read(&destination).unwrap(), b"B");
        // El temporal ya no está.
        assert!(!seen.unwrap().exists());
        // Si `f` falla, no se escribe nada en el destino.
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
        let z = dir.path().join("salida.zip");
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
        // Uno de otra carpeta de la caché se copia a la de compartir.
        std::fs::create_dir_all(cache.join("renders")).unwrap();
        let p = cache.join("renders").join("deck.pdf");
        std::fs::write(&p, b"%PDF").unwrap();
        let (c, kind) = for_sharing_with(&f, &cache, p.to_str().unwrap()).unwrap();
        assert!(c.starts_with(cache.join(FOLDER)));
        assert_eq!(kind, "application/pdf");
        assert_eq!(std::fs::read(&c).unwrap(), b"%PDF");
        // Uno que ya está en la caché se comparte donde está.
        let (c2, _) = for_sharing_with(&f, &cache, c.to_str().unwrap()).unwrap();
        assert_eq!(c2, c);
        // Una URI se copia y la copia sobrevive (la otra app aún no la ha leído).
        let origin_value = dir.path().join("o");
        std::fs::write(&origin_value, b"zip").unwrap();
        f.files.insert(URI.into(), origin_value);
        f.names.insert(URI.into(), "png.zip".into());
        let (c3, kind3) = for_sharing_with(&f, &cache, URI).unwrap();
        assert_eq!(kind3, "application/zip");
        assert!(c3.exists());
        // Lo que no existe no se comparte.
        let e = for_sharing_with(&f, &cache, "/no/existe.pdf").unwrap_err();
        assert_eq!(e.code, ErrorCode::NotFound);
    }

    #[test]
    fn sharing_takes_nothing_outside_cache() {
        let (dir, f, cache) = set_up();
        // Lo de la app (la base, la clave del nodo) o de la persona: no.
        let data = dir.path().join("data").join("identidad");
        std::fs::create_dir_all(&data).unwrap();
        let key = data.join("clave");
        std::fs::write(&key, b"secreto").unwrap();
        let e = for_sharing_with(&f, &cache, key.to_str().unwrap()).unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidInput);
        // Ni con `..` desde la caché.
        std::fs::create_dir_all(cache.join(FOLDER)).unwrap();
        let detour = cache
            .join(FOLDER)
            .join("..")
            .join("..")
            .join("data")
            .join("identidad")
            .join("clave");
        let e = for_sharing_with(&f, &cache, detour.to_str().unwrap()).unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidInput);
        // Ni por un enlace dentro de la caché que apunte fuera.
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
