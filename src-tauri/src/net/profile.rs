//! **Test profiles** (`TAPETE_PERFIL=<name>`, debug only): opening two or
//! more instances of the app on the same device with different identities,
//! to test networked play. Each profile has its own data,
//! cache and log folders (`…/profiles/<name>`), its own web view
//! directory (so they do not share `localStorage`: language, preferences,
//! seen tutorials) and no saved window state. In release it does
//! nothing.

use std::path::{Path, PathBuf};

/// This instance's profile, if any.
pub fn current() -> Option<String> {
    from(
        std::env::var("TAPETE_PERFIL").ok().as_deref(),
        cfg!(debug_assertions),
    )
}

/// The profile for a `TAPETE_PERFIL` value: only in debug and with a simple
/// name (letters, digits, `-` and `_`, up to 32), to use it as a folder.
pub fn from(value: Option<&str>, debug: bool) -> Option<String> {
    let v = value?.trim();
    let is_valid = !v.is_empty()
        && v.len() <= 32
        && v.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    (debug && is_valid).then(|| v.to_ascii_lowercase())
}

/// A profile's folder inside one of the app's. The one 4.1 made (`perfiles/<name>`) is moved here
/// first; if it cannot be, it stays in use.
pub fn folder(base: &Path, profile: Option<&str>) -> PathBuf {
    let Some(p) = profile else {
        return base.to_path_buf();
    };
    let new = base.join("profiles").join(p);
    let old = base.join("perfiles").join(p);
    if old.is_dir() && !new.exists() {
        let moved = std::fs::create_dir_all(base.join("profiles"))
            .and_then(|()| std::fs::rename(&old, &new));
        if let Err(e) = moved {
            tracing::warn!("could not rename the profile folder: {e}");
            return old;
        }
    }
    new
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_in_debug_with_a_simple_name() {
        assert_eq!(from(Some("a"), true).as_deref(), Some("a"));
        assert_eq!(from(Some("Jugador_2"), true).as_deref(), Some("jugador_2"));
        // In release, nothing.
        assert_eq!(from(Some("a"), false), None);
        for bad in ["", "  ", "../x", "a/b", "con espacio", &"x".repeat(33)] {
            assert_eq!(from(Some(bad), true), None, "{bad:?}");
        }
        assert_eq!(from(None, true), None);
    }

    #[test]
    fn folders_are_separate() {
        let base = Path::new("/datos");
        assert_eq!(folder(base, None), PathBuf::from("/datos"));
        assert_eq!(folder(base, Some("b")), PathBuf::from("/datos/profiles/b"));
    }

    #[test]
    fn the_4_1_profile_folder_is_moved() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("perfiles/b");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("x"), "x").unwrap();
        let new = folder(dir.path(), Some("b"));
        assert_eq!(new, dir.path().join("profiles/b"));
        assert_eq!(std::fs::read_to_string(new.join("x")).unwrap(), "x");
        assert!(!old.exists());
    }
}
