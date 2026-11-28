//! **The folders and files of the app data**, named in English since 4.2. 4.1 named them in
//! Spanish: at startup each old one is moved to its new name ([`migrate`]). Whoever reads or writes
//! asks [`folder`] or [`entry`], which give the old name while it is the only one there, so a move
//! that failed (a file held open on Windows) loses nothing.
//!
//! The identity folder is not here: it has stricter rules (`net::identity`).

use std::path::{Path, PathBuf};

/// The folders: new name and the one 4.1 used.
const FOLDERS: [(&str, &str); 9] = [
    (GAMES, "partidas"),
    (FRAMES, "marcos"),
    (SYMBOLS, "simbolos"),
    (FONTS, "fuentes"),
    (CJK_FONTS, "letras-cjk"),
    (MODELS, "modelos"),
    (ICONS, "iconos"),
    (THEMES, "temas"),
    (FRIENDS, "amigos"),
];

pub const GAMES: &str = "games";
pub const FRAMES: &str = "frames";
pub const SYMBOLS: &str = "symbols";
pub const FONTS: &str = "fonts";
pub const CJK_FONTS: &str = "cjk-fonts";
pub const MODELS: &str = "models";
pub const ICONS: &str = "icons";
pub const THEMES: &str = "themes";
pub const FRIENDS: &str = "friends";

/// The files and subfolders inside them: folder, new name and the one 4.1 used.
const ENTRIES: [(&str, &str, &str); 9] = [
    (GAMES, "current.json.gz", "actual.json.gz"),
    (GAMES, "images", "imagenes"),
    (SYMBOLS, "index.json", "indice.json"),
    (FONTS, "licenses", "licencias"),
    (ICONS, "chosen.json", "elegidos.json"),
    (THEMES, "fonts", "fuentes"),
    (FRIENDS, "notification-texts.json", "textos-avisos.json"),
    (FRIENDS, "notified.json", "avisados.json"),
    (FRIENDS, "aliases.json", "alias.json"),
];

/// `dir/new`, unless only `dir/old` is there.
fn current(dir: &Path, new: &str, old: &str) -> PathBuf {
    let named = dir.join(new);
    if named.exists() || !dir.join(old).exists() {
        named
    } else {
        dir.join(old)
    }
}

/// The folder `name` (one of the constants above) of the data directory.
pub fn folder(data: &Path, name: &str) -> PathBuf {
    match FOLDERS.iter().find(|(new, _)| *new == name) {
        Some((new, old)) => current(data, new, old),
        None => data.join(name),
    }
}

/// The file or subfolder `name` inside the folder `parent`.
pub fn entry(data: &Path, parent: &str, name: &str) -> PathBuf {
    let dir = folder(data, parent);
    match ENTRIES
        .iter()
        .find(|(f, new, _)| *f == parent && *new == name)
    {
        Some((_, new, old)) => current(&dir, new, old),
        None => dir.join(name),
    }
}

/// Moves what still has a 4.1 name. Safe to call at every startup: nothing is ever overwritten or
/// deleted, and what cannot be moved stays where it is.
pub fn migrate(data: &Path) {
    for (new, old) in FOLDERS {
        move_into(&data.join(old), &data.join(new));
    }
    for (parent, new, old) in ENTRIES {
        let dir = folder(data, parent);
        move_into(&dir.join(old), &dir.join(new));
    }
}

/// Renames `from` to `to`. If both are folders (4.1 was run again after the move, say), what `to`
/// does not have yet is moved into it; a file that is in both stays in both places.
fn move_into(from: &Path, to: &Path) {
    if !from.exists() {
        return;
    }
    if !to.exists() {
        if let Err(e) = std::fs::rename(from, to) {
            tracing::warn!("could not rename {}: {e}", from.display());
        }
        return;
    }
    if from.is_dir() && to.is_dir() {
        if let Ok(entries) = std::fs::read_dir(from) {
            for e in entries.flatten() {
                move_into(&e.path(), &to.join(e.file_name()));
            }
        }
        // Only goes if it was left empty.
        let _ = std::fs::remove_dir(from);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(data: &Path, path: &str, text: &str) {
        let p = data.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    fn read(path: PathBuf) -> String {
        std::fs::read_to_string(path).unwrap()
    }

    #[test]
    fn old_names_are_moved_with_their_content() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path();
        write(data, "partidas/actual.json.gz", "game");
        write(data, "partidas/imagenes/ab/x.jpg", "image");
        write(data, "temas/fuentes/a.woff2", "font");
        write(data, "temas/t.json", "theme");
        write(data, "marcos/mine/pack.json", "pack");
        // Before moving, the old names are the ones given.
        assert_eq!(read(entry(data, GAMES, "current.json.gz")), "game");
        migrate(data);
        migrate(data);
        assert_eq!(read(data.join("games/current.json.gz")), "game");
        assert_eq!(read(data.join("games/images/ab/x.jpg")), "image");
        assert_eq!(read(data.join("themes/fonts/a.woff2")), "font");
        assert_eq!(read(data.join("themes/t.json")), "theme");
        assert_eq!(read(data.join("frames/mine/pack.json")), "pack");
        for old in ["partidas", "temas", "marcos"] {
            assert!(!data.join(old).exists(), "{old}");
        }
        assert_eq!(entry(data, GAMES, "images"), data.join("games/images"));
        assert_eq!(folder(data, FRIENDS), data.join("friends"));
    }

    #[test]
    fn when_both_exist_nothing_is_lost() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path();
        write(data, "fonts/new.ttf", "new");
        write(data, "fonts/same.ttf", "kept");
        write(data, "fuentes/old.ttf", "old");
        write(data, "fuentes/same.ttf", "other");
        migrate(data);
        assert_eq!(read(data.join("fonts/new.ttf")), "new");
        assert_eq!(read(data.join("fonts/old.ttf")), "old");
        assert_eq!(read(data.join("fonts/same.ttf")), "kept");
        assert_eq!(read(data.join("fuentes/same.ttf")), "other");
    }

    #[test]
    fn a_new_installation_uses_the_new_names() {
        let dir = tempfile::tempdir().unwrap();
        migrate(dir.path());
        assert_eq!(
            entry(dir.path(), FRIENDS, "aliases.json"),
            dir.path().join("friends/aliases.json")
        );
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}
