//! **Perfiles de prueba** (`PB_PERFIL=<nombre>`, solo en debug): abrir dos o
//! más instancias de la app en el mismo equipo con identidades distintas,
//! para probar la partida en red. Cada perfil tiene sus propias carpetas de
//! datos, caché y registro (`…/perfiles/<nombre>`), su propio directorio de
//! la vista web (así no comparten `localStorage`: idioma, preferencias,
//! tutoriales vistos) y sin el estado guardado de la ventana. En release no
//! hace nada.

use std::path::{Path, PathBuf};

/// El perfil de esta instancia, si hay uno.
pub fn current() -> Option<String> {
    from(
        std::env::var("PB_PERFIL").ok().as_deref(),
        cfg!(debug_assertions),
    )
}

/// El perfil para un valor de `PB_PERFIL`: solo en debug y con un nombre
/// sencillo (letras, números, `-` y `_`, hasta 32), para usarlo de carpeta.
pub fn from(value: Option<&str>, debug: bool) -> Option<String> {
    let v = value?.trim();
    let is_valid = !v.is_empty()
        && v.len() <= 32
        && v.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    (debug && is_valid).then(|| v.to_ascii_lowercase())
}

/// La carpeta de un perfil dentro de una de la app.
pub fn folder(base: &Path, profile: Option<&str>) -> PathBuf {
    match profile {
        Some(p) => base.join("perfiles").join(p),
        None => base.to_path_buf(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_in_debug_with_a_simple_name() {
        assert_eq!(from(Some("a"), true).as_deref(), Some("a"));
        assert_eq!(from(Some("Jugador_2"), true).as_deref(), Some("jugador_2"));
        // En release, nada.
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
        assert_eq!(folder(base, Some("b")), PathBuf::from("/datos/perfiles/b"));
    }
}
