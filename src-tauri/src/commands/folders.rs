//! **Las últimas carpetas**: dónde se importó algo por última vez (imágenes,
//! decks) y dónde se exportó (PDF, decks), por separado, para que los
//! diálogos de ficheros empiecen ahí.

use std::path::Path;

use serde::Deserialize;
use tauri::State;
use ts_rs::TS;

use crate::error::AppResult;
use crate::state::AppState;
use crate::store::settings;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum FolderKind {
    #[serde(rename = "importar")]
    Import,
    #[serde(rename = "exportar")]
    Export,
}

fn settings_key(kind: FolderKind) -> &'static str {
    match kind {
        FolderKind::Import => "carpeta_importar",
        FolderKind::Export => "carpeta_exportar",
    }
}

/// La carpeta de una ruta elegida: la propia si es una carpeta; si no (un
/// fichero, exista o no todavía), la que lo contiene.
fn folder_of(path: &Path) -> Option<&Path> {
    if path.is_dir() {
        Some(path)
    } else {
        path.parent().filter(|p| !p.as_os_str().is_empty())
    }
}

/// Recuerda la carpeta de `ruta` (un fichero o una carpeta). En móvil no se
/// recuerda nada: lo que da el selector del sistema es un `content://`, no una
/// ruta con carpeta.
#[tauri::command]
pub fn folder_remember(
    state: State<'_, AppState>,
    kind: FolderKind,
    path: String,
) -> AppResult<()> {
    if cfg!(mobile) || crate::file_access::is_uri(&path) {
        return Ok(());
    }
    if let Some(dir) = folder_of(Path::new(&path)) {
        settings::set(&state.db, settings_key(kind), &dir.to_string_lossy())?;
    }
    Ok(())
}

/// La ruta con la que abrir el diálogo: la última carpeta de ese tipo (si
/// sigue existiendo) y, si se da, el nombre del fichero dentro de ella.
#[tauri::command]
pub fn folder_initial(
    state: State<'_, AppState>,
    kind: FolderKind,
    name: Option<String>,
) -> AppResult<Option<String>> {
    if cfg!(mobile) {
        return Ok(name);
    }
    let Some(dir) = settings::get(&state.db, settings_key(kind))? else {
        return Ok(name);
    };
    let dir = Path::new(&dir);
    if !dir.is_dir() {
        return Ok(name);
    }
    Ok(Some(match name {
        Some(n) => dir.join(n).to_string_lossy().into_owned(),
        None => dir.to_string_lossy().into_owned(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_of_a_path() {
        let tmp = std::env::temp_dir();
        assert_eq!(folder_of(&tmp), Some(tmp.as_path()));
        let f = tmp.join("no-existe-todavia.pdf");
        assert_eq!(folder_of(&f), Some(tmp.as_path()));
        assert_eq!(folder_of(Path::new("suelto.pdf")), None);
    }
}
