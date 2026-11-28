//! **La identidad de la instalación**: la clave con la que se conecta a los
//! demás (y, en la Fase F, al servidor). Es una clave ed25519 de iroh: su
//! parte pública es el `EndpointId` con el que los demás la reconocen, y
//! sirve también para firmar el reto del servidor (`SecretKey::sign`).
//!
//! Se crea la primera vez y se guarda en `app_data_dir/identidad/clave`
//! (32 bytes, permisos 0600 en Unix), nunca en la base de datos ni en el
//! registro. Borrar la carpeta crea una nueva.
//!
//! En Android va **sellada** con una clave del Android Keystore
//! (`identidad/clave.sellada`, [`Cofre`]): copiar el fichero fuera del móvil no
//! sirve de nada, y la carpeta no entra en la copia automática de Google. La
//! clave de quien ya tenía la app se sella al arrancar, y el fichero en claro solo
//! se borra tras comprobar que lo sellado se abre y da la misma clave.
//!
//! El apodo y el avatar van en
//! `app_settings` (`red.apodo`, `red.avatar`); el avatar, protegido del
//! borrado de imágenes en `blob_refs` (`owner_kind = 'red'`).

use std::path::Path;

use iroh::SecretKey;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::{AppError, AppResult, ErrorCode};
use crate::store::db::Db;
use crate::store::settings;

/// Donde el sistema guarda secretos que no salen del equipo (`android.rs`: el
/// Android Keystore). Detrás de un trait para poder probarlo sin Android.
pub trait Vault {
    fn seal(&self, plain: &[u8]) -> AppResult<Vec<u8>>;
    fn open(&self, sealed_bytes: &[u8]) -> AppResult<Vec<u8>>;
}

const PLAINTEXT_FILE: &str = "clave";
const SEALED_FILE: &str = "clave.sellada";
const PREVIOUS_FILE: &str = "clave.anterior";
const PREVIOUS_SEALED_FILE: &str = "clave.sellada.anterior";

fn from_bytes(bytes: &[u8]) -> Option<SecretKey> {
    <[u8; 32]>::try_from(bytes)
        .ok()
        .map(|b| SecretKey::from_bytes(&b))
}

fn read_plaintext(path: &Path) -> Option<SecretKey> {
    std::fs::read(path).ok().and_then(|b| from_bytes(&b))
}

/// Sella estos bytes y comprueba que se abren y dan lo mismo. 🛑 Sin esa
/// comprobación no se borra nunca lo que hay en claro: una identidad perdida no se
/// recupera (los playgroups van por ella).
fn seal_checked(vault: &dyn Vault, plain: &[u8]) -> AppResult<Vec<u8>> {
    let sealed_bytes = vault.seal(plain)?;
    if vault.open(&sealed_bytes)? != plain {
        return Err(AppError::new(ErrorCode::Internal).with("detalle", "cofre"));
    }
    Ok(sealed_bytes)
}

/// Guarda la clave donde toca. Si el cofre falla, en claro: mejor con los permisos
/// de siempre que sin identidad.
fn save_key(folder: &Path, key: &SecretKey, vault: Option<&dyn Vault>) -> AppResult<()> {
    if let Some(c) = vault {
        match seal_checked(c, &key.to_bytes()) {
            Ok(sealed_bytes) => {
                write_private(&folder.join(SEALED_FILE), &sealed_bytes)?;
                let _ = std::fs::remove_file(folder.join(PLAINTEXT_FILE));
                return Ok(());
            }
            Err(e) => {
                tracing::warn!(codigo = ?e.code, "identidad: no se pudo sellar, sigue en claro");
            }
        }
    }
    write_private(&folder.join(PLAINTEXT_FILE), &key.to_bytes())
}

/// La identidad de antes de importar otra: tampoco se queda en claro.
fn seal_previous(folder: &Path, vault: &dyn Vault) {
    let path = folder.join(PREVIOUS_FILE);
    let Ok(bytes) = std::fs::read(&path) else {
        return;
    };
    let sealed = seal_checked(vault, &bytes)
        .and_then(|s| write_private(&folder.join(PREVIOUS_SEALED_FILE), &s));
    if sealed.is_ok() {
        let _ = std::fs::remove_file(path);
    }
}

/// La clave de la instalación: la guardada, o una nueva. Con `cofre`, la deja
/// sellada aunque la encuentre en claro.
pub fn load_or_create(dir: &Path, vault: Option<&dyn Vault>) -> AppResult<SecretKey> {
    let folder = dir.join("identidad");
    let path = folder.join(PLAINTEXT_FILE);
    let sealed = folder.join(SEALED_FILE);
    let plain_key = read_plaintext(&path);
    if let Some(c) = vault {
        seal_previous(&folder, c);
        if let Ok(bytes) = std::fs::read(&sealed) {
            match c.open(&bytes).ok().as_deref().and_then(from_bytes) {
                Some(key) => {
                    // Lo de en claro, si es otra clave, es lo último que se escribió (un
                    // importar que no pudo sellar): no se borra sin comprobarlo.
                    if let Some(c) = plain_key {
                        if c.to_bytes() != key.to_bytes() {
                            tracing::warn!(
                                "identidad: lo de en claro no es lo sellado; se usa lo de en claro"
                            );
                            return Ok(c);
                        }
                    }
                    // Un sellado que se cortó antes de borrar lo de antes.
                    let _ = std::fs::remove_file(&path);
                    return Ok(key);
                }
                None => {
                    tracing::warn!("identidad: lo sellado no se abre");
                    if plain_key.is_none() {
                        // No se borra: puede ser un fallo pasajero del Keystore.
                        let _ = std::fs::rename(&sealed, folder.join("clave.sellada.ilegible"));
                    }
                }
            }
        }
    }
    if let Some(key) = plain_key {
        if vault.is_some() {
            save_key(&folder, &key, vault)?;
        }
        return Ok(key);
    }
    if path.exists() {
        tracing::warn!("la clave de la identidad no se pudo leer: se crea otra");
    }
    let key = SecretKey::generate();
    std::fs::create_dir_all(&folder)?;
    save_key(&folder, &key, vault)?;
    Ok(key)
}

/// Lo que lleva el fichero de la identidad exportada. Quien lo tenga puede
/// jugar como esta instalación: se guarda con permiso solo del usuario.
#[derive(Serialize, Deserialize)]
struct IdentityFile {
    #[serde(rename = "tipo")]
    kind: String,
    version: u32,
    /// La clave secreta, en hexadecimal (64 caracteres).
    #[serde(rename = "clave")]
    key: String,
    /// La clave pública, para comprobar que es la que se quería.
    id: String,
}

const FILE_KIND: &str = "proxy-builder-identidad";
/// Un fichero de identidad de verdad mide unos 200 bytes.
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

/// Guarda la identidad en `ruta` (para llevarla a otro equipo o tener copia).
pub fn export_identity(key: &SecretKey, path: &Path) -> AppResult<()> {
    let f = IdentityFile {
        kind: FILE_KIND.into(),
        version: 1,
        key: to_hex(&key.to_bytes()),
        id: key.public().to_string(),
    };
    let json = serde_json::to_vec_pretty(&f)
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))?;
    write_private(path, &json)
}

/// Lee un fichero de identidad exportado y comprueba que es válido.
pub fn read_identity_file(path: &Path) -> AppResult<SecretKey> {
    let bad = || AppError::new(ErrorCode::InvalidInput).with("motivo", "identidad");
    let meta = std::fs::metadata(path)?;
    if !meta.is_file() || meta.len() > MAX_FILE {
        return Err(bad());
    }
    let f: IdentityFile = serde_json::from_slice(&std::fs::read(path)?).map_err(|_| bad())?;
    if f.kind != FILE_KIND || f.version != 1 {
        return Err(bad());
    }
    let key = SecretKey::from_bytes(&from_hex(&f.key).ok_or_else(bad)?);
    if key.public().to_string() != f.id {
        return Err(bad());
    }
    Ok(key)
}

/// Pone la identidad del fichero `ruta` como la de la instalación (`dir` es
/// la carpeta de datos). La anterior se queda en `identidad/clave.anterior`,
/// (o `clave.sellada.anterior`), por si fue un error. Devuelve la clave nueva.
pub fn import_file(dir: &Path, path: &Path, vault: Option<&dyn Vault>) -> AppResult<SecretKey> {
    let key = read_identity_file(path)?;
    let folder = dir.join("identidad");
    std::fs::create_dir_all(&folder)?;
    for (current, previous) in [
        (PLAINTEXT_FILE, PREVIOUS_FILE),
        (SEALED_FILE, PREVIOUS_SEALED_FILE),
    ] {
        if folder.join(current).exists() {
            let _ = std::fs::copy(folder.join(current), folder.join(previous));
        }
    }
    save_key(&folder, &key, vault)?;
    Ok(key)
}

/// Escribe un fichero que solo puede leer el usuario (0600 en Unix), de una vez.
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

/// Lo que la pantalla sabe de la identidad.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Identity {
    /// La clave pública (el `EndpointId`), en texto.
    pub id: String,
    #[serde(rename = "apodo")]
    pub nickname: String,
    /// Una huella de blob (la imagen elegida), si hay.
    pub avatar: Option<String>,
}

const NICKNAME: &str = "red.apodo";
const AVATAR: &str = "red.avatar";
/// Lo más largo que puede ser un apodo.
pub const MAX_NICKNAME: usize = 32;

pub fn read(db: &Db, key: &SecretKey) -> AppResult<Identity> {
    Ok(Identity {
        id: key.public().to_string(),
        nickname: settings::get(db, NICKNAME)?.unwrap_or_default(),
        avatar: settings::get(db, AVATAR)?.filter(|a| crate::store::blobs::is_fingerprint(a)),
    })
}

/// Cambia solo el apodo: el nombre con el que este equipo se presenta al pasar
/// decks. Vacío, vuelve al que le da el sistema.
pub fn save_nickname(db: &Db, nickname: &str) -> AppResult<()> {
    let nickname = crate::transfer::protocol::clean_nickname(nickname);
    settings::set(db, NICKNAME, &nickname)
}

/// Cambia el apodo (sin espacios de más y hasta `MAX_APODO` caracteres) y el avatar.
pub fn save(db: &Db, nickname: &str, avatar: Option<&str>) -> AppResult<()> {
    let nickname = nickname.split_whitespace().collect::<Vec<_>>().join(" ");
    if nickname.chars().count() > MAX_NICKNAME {
        return Err(AppError::new(ErrorCode::InvalidInput).with("motivo", "apodo"));
    }
    if avatar.is_some_and(|a| !crate::store::blobs::is_fingerprint(a)) {
        return Err(AppError::new(ErrorCode::InvalidInput).with("motivo", "avatar"));
    }
    {
        // El avatar se protege del borrado de imágenes como el tapete. La
        // conexión se suelta antes de `settings::set`, que la vuelve a pedir.
        let c = db.conn()?;
        c.execute(
            "DELETE FROM blob_refs WHERE owner_kind = 'red' AND owner_id = 'avatar'",
            [],
        )?;
        match avatar {
            Some(a) => {
                c.execute(
                    "INSERT OR IGNORE INTO blob_refs (owner_kind, owner_id, blob) VALUES ('red', 'avatar', ?1)",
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

    /// Un cofre de mentira, con sus maneras de fallar.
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
        dir.join("identidad").join(f).exists()
    }

    #[test]
    fn existing_key_is_sealed_and_stays_the_same() {
        let dir = tempfile::tempdir().unwrap();
        let before = load_or_create(dir.path(), None).unwrap();
        assert!(has(dir.path(), PLAINTEXT_FILE));
        let c = TestVault::default();
        let after = load_or_create(dir.path(), Some(&c)).unwrap();
        assert_eq!(after.public(), before.public());
        assert!(!has(dir.path(), PLAINTEXT_FILE), "ya no queda en claro");
        assert!(has(dir.path(), SEALED_FILE));
        // Lo sellado no es la clave.
        let sealed_bytes = std::fs::read(dir.path().join("identidad").join(SEALED_FILE)).unwrap();
        assert_ne!(&sealed_bytes[..32], &before.to_bytes()[..]);
        // Y al volver a arrancar, la misma.
        assert_eq!(
            load_or_create(dir.path(), Some(&c)).unwrap().public(),
            before.public()
        );
        // Una instalación nueva nace sellada.
        let fresh = tempfile::tempdir().unwrap();
        let k = load_or_create(fresh.path(), Some(&c)).unwrap();
        assert!(!has(fresh.path(), PLAINTEXT_FILE));
        assert_eq!(
            load_or_create(fresh.path(), Some(&c)).unwrap().public(),
            k.public()
        );
    }

    #[test]
    fn vault_failure_keeps_the_identity() {
        let dir = tempfile::tempdir().unwrap();
        let k = load_or_create(dir.path(), None).unwrap();
        // No sella: sigue en claro.
        let c = TestVault {
            fails_seal: true,
            ..Default::default()
        };
        assert_eq!(
            load_or_create(dir.path(), Some(&c)).unwrap().public(),
            k.public()
        );
        assert!(has(dir.path(), PLAINTEXT_FILE));
        // Sella pero lo sellado no da lo mismo: no se borra lo que hay en claro.
        let c = TestVault {
            seals_wrong: true,
            ..Default::default()
        };
        assert_eq!(
            load_or_create(dir.path(), Some(&c)).unwrap().public(),
            k.public()
        );
        assert!(has(dir.path(), PLAINTEXT_FILE));
        assert!(!has(dir.path(), SEALED_FILE));
        // Corte entre escribir lo sellado y borrar lo de antes: se termina al volver.
        let good = TestVault::default();
        write_private(
            &dir.path().join("identidad").join(SEALED_FILE),
            &good.seal(&k.to_bytes()).unwrap(),
        )
        .unwrap();
        assert_eq!(
            load_or_create(dir.path(), Some(&good)).unwrap().public(),
            k.public()
        );
        assert!(!has(dir.path(), PLAINTEXT_FILE));
        // Lo sellado no se abre y no hay en claro: se guarda aparte, no se borra.
        let broken = TestVault {
            fails_open: true,
            ..Default::default()
        };
        let another = load_or_create(dir.path(), Some(&broken)).unwrap();
        assert_ne!(another.public(), k.public());
        assert!(has(dir.path(), "clave.sellada.ilegible"));
    }

    #[test]
    fn plaintext_differing_from_sealed_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let c = TestVault::default();
        load_or_create(dir.path(), Some(&c)).unwrap();
        let fresh = SecretKey::generate();
        write_private(
            &dir.path().join("identidad").join(PLAINTEXT_FILE),
            &fresh.to_bytes(),
        )
        .unwrap();
        assert_eq!(
            load_or_create(dir.path(), Some(&c)).unwrap().public(),
            fresh.public()
        );
        assert!(has(dir.path(), PLAINTEXT_FILE));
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
        assert!(!has(dir.path(), PLAINTEXT_FILE));
        assert_eq!(
            load_or_create(dir.path(), Some(&c)).unwrap().public(),
            outside_key.public()
        );
        // La de antes se conserva, también sellada.
        let old = std::fs::read(dir.path().join("identidad").join(PREVIOUS_SEALED_FILE)).unwrap();
        assert_eq!(
            from_bytes(&c.open(&old).unwrap()).unwrap().public(),
            mine.public()
        );
        // Una `clave.anterior` en claro de antes de sellar, también entra al cofre.
        let other = tempfile::tempdir().unwrap();
        let k = load_or_create(other.path(), None).unwrap();
        import_file(other.path(), &file, None).unwrap();
        assert!(has(other.path(), PREVIOUS_FILE));
        load_or_create(other.path(), Some(&c)).unwrap();
        assert!(!has(other.path(), PREVIOUS_FILE));
        let s = std::fs::read(other.path().join("identidad").join(PREVIOUS_SEALED_FILE)).unwrap();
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
            let m = std::fs::metadata(dir.path().join("identidad/clave")).unwrap();
            assert_eq!(m.permissions().mode() & 0o777, 0o600);
        }
    }

    #[test]
    fn export_then_import_elsewhere_is_same_identity() {
        let origin = tempfile::tempdir().unwrap();
        let a = load_or_create(origin.path(), None).unwrap();
        let file = origin.path().join("mi-identidad.json");
        export_identity(&a, &file).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let m = std::fs::metadata(&file).unwrap();
            assert_eq!(m.permissions().mode() & 0o777, 0o600);
        }
        // Otro equipo, con su propia clave.
        let destination = tempfile::tempdir().unwrap();
        let b = load_or_create(destination.path(), None).unwrap();
        assert_ne!(a.public(), b.public());
        let fresh = import_file(destination.path(), &file, None).unwrap();
        assert_eq!(fresh.public(), a.public());
        // Queda guardada: al volver a arrancar es la misma, y la vieja se conserva.
        assert_eq!(
            load_or_create(destination.path(), None).unwrap().public(),
            a.public()
        );
        let old = std::fs::read(destination.path().join("identidad/clave.anterior")).unwrap();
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
            // La clave no corresponde al id.
            format!(
                r#"{{"tipo":"{FILE_KIND}","version":1,"clave":"{}","id":"{}"}}"#,
                "00".repeat(32),
                k.public()
            )
            .into_bytes(),
            // Demasiado grande.
            vec![b' '; 10_000],
        ];
        for (i, m) in bad_ones.iter().enumerate() {
            let f = dir.path().join(format!("malo{i}.json"));
            std::fs::write(&f, m).unwrap();
            assert!(import_file(dir.path(), &f, None).is_err(), "malo {i}");
        }
        assert_eq!(
            load_or_create(dir.path(), None).unwrap().public(),
            k.public()
        );
        assert!(import_file(dir.path(), &dir.path().join("no-existe.json"), None).is_err());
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
