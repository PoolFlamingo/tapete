//! **The installation's identity**: the key used to connect to the
//! others (and, in Phase F, to the server). It is an iroh ed25519 key: its
//! public part is the `EndpointId` the others recognize it by, and it
//! also serves to sign the server's challenge (`SecretKey::sign`).
//!
//! It is created the first time and saved in `app_data_dir/identity/key`
//! (32 bytes, 0600 permissions on Unix), never in the database or in the
//! log. Deleting the folder creates a new one.
//!
//! 4.1 kept it in `identidad/clave`: at startup it is copied to `identity/`,
//! the copy is read back and only if it gives the same key is the old one
//! deleted. On any doubt the old folder stays in use ([`move_old_folder`]).
//!
//! On Android it goes **sealed** with an Android Keystore key
//! (`identity/key.sealed`, [`Vault`]): copying the file off the phone is of
//! no use, and the folder is not in Google's automatic backup. The
//! key of whoever already had the app is sealed at startup, and the plaintext file is only
//! deleted after checking that the sealed one opens and gives the same key.
//!
//! The nickname and avatar go in
//! `app_settings` (`net.nickname`, `net.avatar`); the avatar, protected from
//! image deletion in `blob_refs` (`owner_kind = 'net'`).

use std::path::Path;

use iroh::SecretKey;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::{AppError, AppResult, ErrorCode};
use crate::store::db::Db;
use crate::store::settings;

/// Where the system keeps secrets that do not leave the device (`android.rs`: the
/// Android Keystore). Behind a trait to be able to test it without Android.
pub trait Vault {
    fn seal(&self, plain: &[u8]) -> AppResult<Vec<u8>>;
    fn open(&self, sealed_bytes: &[u8]) -> AppResult<Vec<u8>>;
}

/// The identity folder and its files.
struct Names {
    folder: &'static str,
    plaintext: &'static str,
    sealed: &'static str,
    previous: &'static str,
    previous_sealed: &'static str,
    unreadable: &'static str,
}

impl Names {
    /// The order in which they are copied and deleted: the plaintext first, because it wins over
    /// the sealed one, so a move cut halfway never changes which key is read.
    fn files(&self) -> [&'static str; 5] {
        [
            self.plaintext,
            self.sealed,
            self.previous,
            self.previous_sealed,
            self.unreadable,
        ]
    }
}

/// 🛑 `FriendNotificationsWorker.kt` and the Android backup rules name these folders and files too.
const CURRENT: Names = Names {
    folder: "identity",
    plaintext: "key",
    sealed: "key.sealed",
    previous: "key.previous",
    previous_sealed: "key.sealed.previous",
    unreadable: "key.sealed.unreadable",
};

/// Those of 4.1.
const OLD: Names = Names {
    folder: "identidad",
    plaintext: "clave",
    sealed: "clave.sellada",
    previous: "clave.anterior",
    previous_sealed: "clave.sellada.anterior",
    unreadable: "clave.sellada.ilegible",
};

/// Whether the folder holds a key in use (not only previous ones).
fn has_key(data: &Path, names: &Names) -> bool {
    let folder = data.join(names.folder);
    folder.join(names.plaintext).exists() || folder.join(names.sealed).exists()
}

/// The folder in use, without moving anything.
fn in_use(data: &Path) -> &'static Names {
    if !has_key(data, &CURRENT) && has_key(data, &OLD) {
        &OLD
    } else {
        &CURRENT
    }
}

/// The key a folder holds, picked as [`load_or_create`] does, without writing anything.
fn peek(data: &Path, names: &Names, vault: Option<&dyn Vault>) -> Option<[u8; 32]> {
    let folder = data.join(names.folder);
    read_plaintext(&folder.join(names.plaintext))
        .or_else(|| {
            let sealed = std::fs::read(folder.join(names.sealed)).ok()?;
            from_bytes(&vault?.open(&sealed).ok()?)
        })
        .map(|k| k.to_bytes())
}

/// Moves the 4.1 identity folder to [`CURRENT`] and says which one to use. 🛑 A lost identity
/// cannot be recovered: copy, check that the copy opens and gives the same key, and only then
/// delete. If anything is not as expected, nothing is deleted.
fn move_old_folder(data: &Path, vault: Option<&dyn Vault>) -> &'static Names {
    if !data.join(OLD.folder).is_dir() {
        return &CURRENT;
    }
    let old_key = peek(data, &OLD, vault);
    if has_key(data, &CURRENT) {
        match (peek(data, &CURRENT, vault), old_key) {
            // A move that was cut: it is finished below.
            (Some(new), Some(old)) if new == old => {}
            (Some(_), None) if !has_key(data, &OLD) => {}
            // The copy does not open and the old one does.
            (None, Some(_)) => return &OLD,
            (None, None) => return if has_key(data, &OLD) { &OLD } else { &CURRENT },
            // Another key: 4.1 was run again afterwards. Both stay.
            _ => return &CURRENT,
        }
    } else if has_key(data, &OLD) && old_key.is_none() {
        // It does not open now (the Keystore may be failing): not touched.
        return &OLD;
    }
    match copy_old_folder(data, vault, old_key) {
        Ok(()) => {
            delete_copied(data);
            &CURRENT
        }
        Err(e) => {
            tracing::warn!(code = ?e.code, "identity: the folder could not be moved yet");
            in_use_after_failure(data)
        }
    }
}

fn in_use_after_failure(data: &Path) -> &'static Names {
    if has_key(data, &OLD) {
        &OLD
    } else {
        &CURRENT
    }
}

/// Copies what the new folder does not have yet and reads it back. What it wrote is removed again
/// if the copy does not give `expected`.
fn copy_old_folder(
    data: &Path,
    vault: Option<&dyn Vault>,
    expected: Option<[u8; 32]>,
) -> AppResult<()> {
    let from = data.join(OLD.folder);
    let to = data.join(CURRENT.folder);
    let mut written = Vec::new();
    let mut copy = || -> AppResult<()> {
        std::fs::create_dir_all(&to)?;
        for (old, new) in OLD.files().into_iter().zip(CURRENT.files()) {
            let (source, target) = (from.join(old), to.join(new));
            if !source.is_file() || target.exists() {
                continue;
            }
            let bytes = std::fs::read(&source)?;
            write_private(&target, &bytes)?;
            written.push(target.clone());
            if std::fs::read(&target)? != bytes {
                return Err(AppError::new(ErrorCode::Io).with("detail", "identity copy"));
            }
        }
        if expected.is_some() && peek(data, &CURRENT, vault) != expected {
            return Err(AppError::new(ErrorCode::Io).with("detail", "identity copy"));
        }
        // The new names must be on disk before the old files go away.
        sync_folder(&to)?;
        sync_folder(data)?;
        Ok(())
    };
    let result = copy();
    if result.is_err() {
        for path in written {
            let _ = std::fs::remove_file(path);
        }
        let _ = std::fs::remove_dir(&to);
    }
    result
}

/// Flushes a folder's entries. Windows cannot open a folder as a file.
fn sync_folder(folder: &Path) -> AppResult<()> {
    #[cfg(unix)]
    std::fs::File::open(folder)?.sync_all()?;
    #[cfg(not(unix))]
    let _ = folder;
    Ok(())
}

/// Deletes the old files whose copy is byte for byte the same, and the old folder if it is left
/// empty.
fn delete_copied(data: &Path) {
    let from = data.join(OLD.folder);
    let to = data.join(CURRENT.folder);
    for (old, new) in OLD.files().into_iter().zip(CURRENT.files()) {
        let source = from.join(old);
        if let (Ok(a), Ok(b)) = (std::fs::read(&source), std::fs::read(to.join(new))) {
            if a == b {
                let _ = std::fs::remove_file(source);
            }
        }
    }
    let _ = std::fs::remove_dir(from);
}

fn from_bytes(bytes: &[u8]) -> Option<SecretKey> {
    <[u8; 32]>::try_from(bytes)
        .ok()
        .map(|b| SecretKey::from_bytes(&b))
}

fn read_plaintext(path: &Path) -> Option<SecretKey> {
    std::fs::read(path).ok().and_then(|b| from_bytes(&b))
}

/// Seals these bytes and checks that they open and give the same. 🛑 Without that
/// check what is in plaintext is never deleted: a lost identity cannot be
/// recovered (the playgroups go by it).
fn seal_checked(vault: &dyn Vault, plain: &[u8]) -> AppResult<Vec<u8>> {
    let sealed_bytes = vault.seal(plain)?;
    if vault.open(&sealed_bytes)? != plain {
        return Err(AppError::new(ErrorCode::Internal).with("detail", "vault"));
    }
    Ok(sealed_bytes)
}

/// Saves the key where it belongs. If the vault fails, in plaintext: better with the usual
/// permissions than without an identity.
fn save_key(
    folder: &Path,
    names: &Names,
    key: &SecretKey,
    vault: Option<&dyn Vault>,
) -> AppResult<()> {
    if let Some(c) = vault {
        match seal_checked(c, &key.to_bytes()) {
            Ok(sealed_bytes) => {
                write_private(&folder.join(names.sealed), &sealed_bytes)?;
                let _ = std::fs::remove_file(folder.join(names.plaintext));
                return Ok(());
            }
            Err(e) => {
                tracing::warn!(code = ?e.code, "identity: could not seal it, still in plaintext");
            }
        }
    }
    write_private(&folder.join(names.plaintext), &key.to_bytes())
}

/// Where the key saved before importing another one is.
#[cfg(test)]
pub(crate) fn previous_key_file(data: &Path, sealed: bool) -> std::path::PathBuf {
    let names = in_use(data);
    data.join(names.folder).join(if sealed {
        names.previous_sealed
    } else {
        names.previous
    })
}

/// The identity from before importing another: it does not stay in plaintext either.
fn seal_previous(folder: &Path, names: &Names, vault: &dyn Vault) {
    let path = folder.join(names.previous);
    let Ok(bytes) = std::fs::read(&path) else {
        return;
    };
    let sealed = seal_checked(vault, &bytes)
        .and_then(|s| write_private(&folder.join(names.previous_sealed), &s));
    if sealed.is_ok() {
        let _ = std::fs::remove_file(path);
    }
}

/// The installation's key: the saved one, or a new one. With `vault`, it leaves it
/// sealed even if it finds it in plaintext.
pub fn load_or_create(dir: &Path, vault: Option<&dyn Vault>) -> AppResult<SecretKey> {
    let names = move_old_folder(dir, vault);
    let folder = dir.join(names.folder);
    let path = folder.join(names.plaintext);
    let sealed = folder.join(names.sealed);
    let plain_key = read_plaintext(&path);
    if let Some(c) = vault {
        seal_previous(&folder, names, c);
        if let Ok(bytes) = std::fs::read(&sealed) {
            match c.open(&bytes).ok().as_deref().and_then(from_bytes) {
                Some(key) => {
                    // What is in plaintext, if it is another key, is the last thing written (an
                    // import that could not seal): it is not deleted without checking it.
                    if let Some(c) = plain_key {
                        if c.to_bytes() != key.to_bytes() {
                            tracing::warn!(
                                "identity: the plaintext is not what is sealed; using the plaintext"
                            );
                            return Ok(c);
                        }
                    }
                    // A sealing that was cut before deleting the previous one.
                    let _ = std::fs::remove_file(&path);
                    return Ok(key);
                }
                None => {
                    tracing::warn!("identity: the sealed key does not open");
                    if plain_key.is_none() {
                        // It is not deleted: it may be a passing Keystore failure.
                        let _ = std::fs::rename(&sealed, folder.join(names.unreadable));
                    }
                }
            }
        }
    }
    if let Some(key) = plain_key {
        if vault.is_some() {
            save_key(&folder, names, &key, vault)?;
        }
        return Ok(key);
    }
    if path.exists() {
        tracing::warn!("the identity key could not be read: creating another");
    }
    let key = SecretKey::generate();
    std::fs::create_dir_all(&folder)?;
    save_key(&folder, names, &key, vault)?;
    Ok(key)
}

/// What the exported identity file carries. Whoever has it can
/// play as this installation: it is saved with permission for the user only.
#[derive(Serialize, Deserialize)]
struct IdentityFile {
    #[serde(alias = "tipo")]
    kind: String,
    version: u32,
    /// The secret key, in hexadecimal (64 characters).
    #[serde(alias = "clave")]
    key: String,
    /// The public key, to check it is the intended one.
    id: String,
}

const FILE_KIND: &str = "tapete-identity";
/// The one up to 4.2: still imported.
const LEGACY_FILE_KIND: &str = "proxy-builder-identidad";
/// 2: English names (4.1.2).
const FILE_VERSION: u32 = 2;
/// A real identity file measures about 200 bytes.
const MAX_FILE: u64 = 4096;

fn to_hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn from_hex(s: &str) -> Option<[u8; 32]> {
    if s.len() != 64 || !s.is_ascii() {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, o) in out.iter_mut().enumerate() {
        *o = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

/// Saves the identity to `path` (to take it to another device or keep a copy).
pub fn export_identity(key: &SecretKey, path: &Path) -> AppResult<()> {
    let f = IdentityFile {
        kind: FILE_KIND.into(),
        version: FILE_VERSION,
        key: to_hex(&key.to_bytes()),
        id: key.public().to_string(),
    };
    let json = serde_json::to_vec_pretty(&f)
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))?;
    write_private(path, &json)
}

/// Reads an exported identity file and checks that it is valid.
pub fn read_identity_file(path: &Path) -> AppResult<SecretKey> {
    let bad = || AppError::new(ErrorCode::InvalidInput).with("reason", "identity");
    let meta = std::fs::metadata(path)?;
    if !meta.is_file() || meta.len() > MAX_FILE {
        return Err(bad());
    }
    let f: IdentityFile = serde_json::from_slice(&std::fs::read(path)?).map_err(|_| bad())?;
    // Version 1 had the 4.1 names (read through aliases).
    if ![FILE_KIND, LEGACY_FILE_KIND].contains(&f.kind.as_str())
        || !(1..=FILE_VERSION).contains(&f.version)
    {
        return Err(bad());
    }
    let key = SecretKey::from_bytes(&from_hex(&f.key).ok_or_else(bad)?);
    if key.public().to_string() != f.id {
        return Err(bad());
    }
    Ok(key)
}

/// Makes the identity in file `path` the installation's (`dir` is
/// the data folder). The previous one stays in `identity/key.previous`
/// (or `key.sealed.previous`), in case it was a mistake. Returns the new key.
pub fn import_file(dir: &Path, path: &Path, vault: Option<&dyn Vault>) -> AppResult<SecretKey> {
    let key = read_identity_file(path)?;
    let names = in_use(dir);
    let folder = dir.join(names.folder);
    std::fs::create_dir_all(&folder)?;
    for (current, previous) in [
        (names.plaintext, names.previous),
        (names.sealed, names.previous_sealed),
    ] {
        if folder.join(current).exists() {
            let _ = std::fs::copy(folder.join(current), folder.join(previous));
        }
    }
    save_key(&folder, names, &key, vault)?;
    Ok(key)
}

/// Writes a file only the user can read (0600 on Unix), in one go.
fn write_private(path: &Path, bytes: &[u8]) -> AppResult<()> {
    use std::io::Write;
    let tmp = path.with_extension("tmp");
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    let mut f = o.open(&tmp)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// What the screen knows about the identity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Identity {
    /// The public key (the `EndpointId`), as text.
    pub id: String,
    #[serde(alias = "apodo")]
    pub nickname: String,
    /// A blob fingerprint (the chosen image), if any.
    pub avatar: Option<String>,
}

const NICKNAME: &str = "net.nickname";
const AVATAR: &str = "net.avatar";
/// The longest a nickname can be.
pub const MAX_NICKNAME: usize = 32;

pub fn read(db: &Db, key: &SecretKey) -> AppResult<Identity> {
    Ok(Identity {
        id: key.public().to_string(),
        nickname: settings::get(db, NICKNAME)?.unwrap_or_default(),
        avatar: settings::get(db, AVATAR)?.filter(|a| crate::store::blobs::is_fingerprint(a)),
    })
}

/// Changes only the nickname: the name this device introduces itself with when transferring
/// decks. Empty, it goes back to the one the system gives it.
pub fn save_nickname(db: &Db, nickname: &str) -> AppResult<()> {
    let nickname = crate::transfer::protocol::clean_nickname(nickname);
    settings::set(db, NICKNAME, &nickname)
}

/// Changes the nickname (without extra spaces and up to `MAX_NICKNAME` characters) and the avatar.
pub fn save(db: &Db, nickname: &str, avatar: Option<&str>) -> AppResult<()> {
    let nickname = nickname.split_whitespace().collect::<Vec<_>>().join(" ");
    if nickname.chars().count() > MAX_NICKNAME {
        return Err(AppError::new(ErrorCode::InvalidInput).with("reason", "nickname"));
    }
    if avatar.is_some_and(|a| !crate::store::blobs::is_fingerprint(a)) {
        return Err(AppError::new(ErrorCode::InvalidInput).with("reason", "avatar"));
    }
    {
        // The avatar is protected from image deletion like the playmat. The
        // connection is released before `settings::set`, which requests it again.
        let c = db.conn()?;
        c.execute(
            "DELETE FROM blob_refs WHERE owner_kind = 'net' AND owner_id = 'avatar'",
            [],
        )?;
        match avatar {
            Some(a) => {
                c.execute(
                    "INSERT OR IGNORE INTO blob_refs (owner_kind, owner_id, blob) VALUES ('net', 'avatar', ?1)",
                    [a],
                )?;
            }
            None => {
                c.execute("DELETE FROM app_settings WHERE key = ?1", [AVATAR])?;
            }
        }
    }
    settings::set(db, NICKNAME, &nickname)?;
    if let Some(a) = avatar {
        settings::set(db, AVATAR, a)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fake vault, with its ways of failing.
    #[derive(Default)]
    struct TestVault {
        fails_seal: bool,
        fails_open: bool,
        seals_wrong: bool,
    }

    impl Vault for TestVault {
        fn seal(&self, plain: &[u8]) -> AppResult<Vec<u8>> {
            if self.fails_seal {
                return Err(AppError::new(ErrorCode::Internal));
            }
            let mut v: Vec<u8> = plain.iter().map(|b| b ^ 0x5a).collect();
            v.push(if self.seals_wrong { 1 } else { 0 });
            Ok(v)
        }
        fn open(&self, sealed_bytes: &[u8]) -> AppResult<Vec<u8>> {
            if self.fails_open {
                return Err(AppError::new(ErrorCode::Internal));
            }
            let (last, rest) = sealed_bytes
                .split_last()
                .ok_or(AppError::new(ErrorCode::Internal))?;
            let mut v: Vec<u8> = rest.iter().map(|b| b ^ 0x5a).collect();
            if *last == 1 {
                v[0] ^= 1;
            }
            Ok(v)
        }
    }

    fn has(dir: &Path, f: &str) -> bool {
        dir.join("identity").join(f).exists()
    }

    fn put(dir: &Path, path: &str, bytes: &[u8]) {
        let p = dir.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, bytes).unwrap();
    }

    fn file(dir: &Path, path: &str) -> Option<Vec<u8>> {
        std::fs::read(dir.join(path)).ok()
    }

    #[test]
    fn the_old_folder_is_moved_with_the_same_key() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "identidad/clave", &[7; 32]);
        put(dir.path(), "identidad/clave.anterior", &[3; 32]);
        let k = load_or_create(dir.path(), None).unwrap();
        assert_eq!(k.to_bytes(), [7; 32]);
        assert_eq!(file(dir.path(), "identity/key").unwrap(), [7; 32]);
        assert_eq!(file(dir.path(), "identity/key.previous").unwrap(), [3; 32]);
        assert!(!dir.path().join("identidad").exists());
        assert_eq!(
            load_or_create(dir.path(), None).unwrap().to_bytes(),
            [7; 32]
        );
    }

    #[test]
    fn a_sealed_old_folder_is_moved_only_if_the_copy_opens() {
        let vault = TestVault::default();
        let sealed = vault.seal(&[9; 32]).unwrap();
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "identidad/clave.sellada", &sealed);
        assert_eq!(
            load_or_create(dir.path(), Some(&vault)).unwrap().to_bytes(),
            [9; 32]
        );
        assert_eq!(file(dir.path(), "identity/key.sealed").unwrap(), sealed);
        assert!(!dir.path().join("identidad").exists());

        // The vault opens the old one but not the copy: the old one stays in use, untouched.
        struct Once(std::cell::Cell<u32>, TestVault);
        impl Vault for Once {
            fn seal(&self, plain: &[u8]) -> AppResult<Vec<u8>> {
                self.1.seal(plain)
            }
            fn open(&self, sealed: &[u8]) -> AppResult<Vec<u8>> {
                self.0.set(self.0.get() + 1);
                if self.0.get() == 2 {
                    return Err(AppError::new(ErrorCode::Internal));
                }
                self.1.open(sealed)
            }
        }
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "identidad/clave.sellada", &sealed);
        let once = Once(Default::default(), TestVault::default());
        assert_eq!(
            load_or_create(dir.path(), Some(&once)).unwrap().to_bytes(),
            [9; 32]
        );
        assert_eq!(file(dir.path(), "identidad/clave.sellada").unwrap(), sealed);
        assert!(!dir.path().join("identity").exists());
        // The next start moves it.
        assert_eq!(
            load_or_create(dir.path(), Some(&vault)).unwrap().to_bytes(),
            [9; 32]
        );
        assert!(!dir.path().join("identidad").exists());
    }

    #[test]
    fn a_cut_move_is_finished_and_two_different_keys_are_both_kept() {
        // Cut after copying the plaintext.
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "identidad/clave", &[7; 32]);
        put(dir.path(), "identidad/clave.anterior", &[3; 32]);
        put(dir.path(), "identity/key", &[7; 32]);
        assert_eq!(
            load_or_create(dir.path(), None).unwrap().to_bytes(),
            [7; 32]
        );
        assert!(!dir.path().join("identidad").exists());
        assert_eq!(file(dir.path(), "identity/key.previous").unwrap(), [3; 32]);

        // 4.1 run again after the move made another key: the new folder wins, nothing is lost.
        put(dir.path(), "identidad/clave", &[5; 32]);
        assert_eq!(
            load_or_create(dir.path(), None).unwrap().to_bytes(),
            [7; 32]
        );
        assert_eq!(file(dir.path(), "identidad/clave").unwrap(), [5; 32]);
        assert_eq!(file(dir.path(), "identity/key").unwrap(), [7; 32]);
    }

    #[test]
    fn existing_key_is_sealed_and_stays_the_same() {
        let dir = tempfile::tempdir().unwrap();
        let before = load_or_create(dir.path(), None).unwrap();
        assert!(has(dir.path(), CURRENT.plaintext));
        let c = TestVault::default();
        let after = load_or_create(dir.path(), Some(&c)).unwrap();
        assert_eq!(after.public(), before.public());
        assert!(!has(dir.path(), CURRENT.plaintext), "no plaintext left");
        assert!(has(dir.path(), CURRENT.sealed));
        // What is sealed is not the key.
        let sealed_bytes = std::fs::read(dir.path().join("identity").join(CURRENT.sealed)).unwrap();
        assert_ne!(&sealed_bytes[..32], &before.to_bytes()[..]);
        // And on starting again, the same one.
        assert_eq!(
            load_or_create(dir.path(), Some(&c)).unwrap().public(),
            before.public()
        );
        // A new installation is born sealed.
        let fresh = tempfile::tempdir().unwrap();
        let k = load_or_create(fresh.path(), Some(&c)).unwrap();
        assert!(!has(fresh.path(), CURRENT.plaintext));
        assert_eq!(
            load_or_create(fresh.path(), Some(&c)).unwrap().public(),
            k.public()
        );
    }

    #[test]
    fn vault_failure_keeps_the_identity() {
        let dir = tempfile::tempdir().unwrap();
        let k = load_or_create(dir.path(), None).unwrap();
        // Does not seal: stays in plaintext.
        let c = TestVault {
            fails_seal: true,
            ..Default::default()
        };
        assert_eq!(
            load_or_create(dir.path(), Some(&c)).unwrap().public(),
            k.public()
        );
        assert!(has(dir.path(), CURRENT.plaintext));
        // Seals but what is sealed does not give the same: the plaintext is not deleted.
        let c = TestVault {
            seals_wrong: true,
            ..Default::default()
        };
        assert_eq!(
            load_or_create(dir.path(), Some(&c)).unwrap().public(),
            k.public()
        );
        assert!(has(dir.path(), CURRENT.plaintext));
        assert!(!has(dir.path(), CURRENT.sealed));
        // Cut between writing the sealed one and deleting the previous one: it finishes on returning.
        let good = TestVault::default();
        write_private(
            &dir.path().join("identity").join(CURRENT.sealed),
            &good.seal(&k.to_bytes()).unwrap(),
        )
        .unwrap();
        assert_eq!(
            load_or_create(dir.path(), Some(&good)).unwrap().public(),
            k.public()
        );
        assert!(!has(dir.path(), CURRENT.plaintext));
        // What is sealed does not open and there is no plaintext: it is set aside, not deleted.
        let broken = TestVault {
            fails_open: true,
            ..Default::default()
        };
        let another = load_or_create(dir.path(), Some(&broken)).unwrap();
        assert_ne!(another.public(), k.public());
        assert!(has(dir.path(), CURRENT.unreadable));
    }

    #[test]
    fn plaintext_differing_from_sealed_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let c = TestVault::default();
        load_or_create(dir.path(), Some(&c)).unwrap();
        let fresh = SecretKey::generate();
        write_private(
            &dir.path().join("identity").join(CURRENT.plaintext),
            &fresh.to_bytes(),
        )
        .unwrap();
        assert_eq!(
            load_or_create(dir.path(), Some(&c)).unwrap().public(),
            fresh.public()
        );
        assert!(has(dir.path(), CURRENT.plaintext));
        assert_eq!(
            load_or_create(dir.path(), Some(&c)).unwrap().public(),
            fresh.public()
        );
    }

    #[test]
    fn import_with_vault_leaves_no_plaintext() {
        let dir = tempfile::tempdir().unwrap();
        let origin = tempfile::tempdir().unwrap();
        let outside_key = load_or_create(origin.path(), None).unwrap();
        let file = origin.path().join("id.json");
        export_identity(&outside_key, &file).unwrap();
        let c = TestVault::default();
        let mine = load_or_create(dir.path(), Some(&c)).unwrap();
        assert_eq!(
            import_file(dir.path(), &file, Some(&c)).unwrap().public(),
            outside_key.public()
        );
        assert!(!has(dir.path(), CURRENT.plaintext));
        assert_eq!(
            load_or_create(dir.path(), Some(&c)).unwrap().public(),
            outside_key.public()
        );
        // The previous one is kept, also sealed.
        let old = std::fs::read(dir.path().join("identity").join(CURRENT.previous_sealed)).unwrap();
        assert_eq!(
            from_bytes(&c.open(&old).unwrap()).unwrap().public(),
            mine.public()
        );
        // A plaintext `clave.anterior` from before sealing also goes into the vault.
        let other = tempfile::tempdir().unwrap();
        let k = load_or_create(other.path(), None).unwrap();
        import_file(other.path(), &file, None).unwrap();
        assert!(has(other.path(), CURRENT.previous));
        load_or_create(other.path(), Some(&c)).unwrap();
        assert!(!has(other.path(), CURRENT.previous));
        let s = std::fs::read(other.path().join("identity").join(CURRENT.previous_sealed)).unwrap();
        assert_eq!(
            from_bytes(&c.open(&s).unwrap()).unwrap().public(),
            k.public()
        );
    }

    #[test]
    fn key_is_created_once_and_kept() {
        let dir = tempfile::tempdir().unwrap();
        let a = load_or_create(dir.path(), None).unwrap();
        let b = load_or_create(dir.path(), None).unwrap();
        assert_eq!(a.public(), b.public());
        let another = tempfile::tempdir().unwrap();
        assert_ne!(
            load_or_create(another.path(), None).unwrap().public(),
            a.public()
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let m = std::fs::metadata(dir.path().join("identity/key")).unwrap();
            assert_eq!(m.permissions().mode() & 0o777, 0o600);
        }
    }

    #[test]
    fn export_then_import_elsewhere_is_same_identity() {
        let origin = tempfile::tempdir().unwrap();
        let a = load_or_create(origin.path(), None).unwrap();
        let file = origin.path().join("my-identity.json");
        export_identity(&a, &file).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let m = std::fs::metadata(&file).unwrap();
            assert_eq!(m.permissions().mode() & 0o777, 0o600);
        }
        // Another device, with its own key.
        let destination = tempfile::tempdir().unwrap();
        let b = load_or_create(destination.path(), None).unwrap();
        assert_ne!(a.public(), b.public());
        let fresh = import_file(destination.path(), &file, None).unwrap();
        assert_eq!(fresh.public(), a.public());
        // It stays saved: on starting again it is the same, and the old one is kept.
        assert_eq!(
            load_or_create(destination.path(), None).unwrap().public(),
            a.public()
        );
        let old = std::fs::read(destination.path().join("identity/key.previous")).unwrap();
        assert_eq!(
            SecretKey::from_bytes(&old.try_into().unwrap()).public(),
            b.public()
        );
    }

    #[test]
    fn a_non_identity_file_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let k = load_or_create(dir.path(), None).unwrap();
        let bad_ones: Vec<Vec<u8>> = vec![
            b"hola".to_vec(),
            br#"{"tipo":"otra-cosa","version":1,"clave":"","id":""}"#.to_vec(),
            // The key does not correspond to the id.
            format!(
                r#"{{"tipo":"{FILE_KIND}","version":1,"clave":"{}","id":"{}"}}"#,
                "00".repeat(32),
                k.public()
            )
            .into_bytes(),
            // Too big.
            vec![b' '; 10_000],
        ];
        for (i, m) in bad_ones.iter().enumerate() {
            let f = dir.path().join(format!("malo{i}.json"));
            std::fs::write(&f, m).unwrap();
            assert!(import_file(dir.path(), &f, None).is_err(), "bad {i}");
        }
        assert_eq!(
            load_or_create(dir.path(), None).unwrap().public(),
            k.public()
        );
        assert!(import_file(dir.path(), &dir.path().join("missing.json"), None).is_err());
    }

    #[test]
    fn key_signs_the_server_challenge() {
        let dir = tempfile::tempdir().unwrap();
        let k = load_or_create(dir.path(), None).unwrap();
        let signature = k.sign(b"reto");
        assert!(k.public().verify(b"reto", &signature).is_ok());
        assert!(k.public().verify(b"otro", &signature).is_err());
    }

    #[test]
    fn nickname_and_avatar() {
        let db = Db::in_memory().unwrap();
        let k = SecretKey::generate();
        assert_eq!(read(&db, &k).unwrap().nickname, "");
        save(&db, "  Pablo   el  de  Zeus ", Some(&"a".repeat(64))).unwrap();
        let i = read(&db, &k).unwrap();
        assert_eq!(i.nickname, "Pablo el de Zeus");
        assert_eq!(i.avatar, Some("a".repeat(64)));
        assert_eq!(i.id, k.public().to_string());
        assert!(save(&db, &"x".repeat(33), None).is_err());
        assert!(save(&db, "ok", Some("no-es-huella")).is_err());
        save(&db, "ok", None).unwrap();
        assert_eq!(read(&db, &k).unwrap().avatar, None);
    }
}
