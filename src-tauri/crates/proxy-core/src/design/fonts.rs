//! **Fonts**: the catalog of families the engine uses. Only those loaded
//! here (never the system ones), so that a card comes out the same on any
//! computer.

use std::collections::HashSet;

use parley::fontique::{
    Blob, Collection, CollectionOptions, FallbackKey, FamilyId, GenericFamily, Language, Script,
    SourceCache,
};
use parley::FontContext;

use super::model::WritingSystem;
use super::DesignError;

/// The loaded fonts, ready to lay out.
pub struct Fonts {
    pub(crate) fcx: FontContext,
    /// The East Asian writing systems with fonts loaded (`load_cjk`).
    cjk: HashSet<WritingSystem>,
}

impl Default for Fonts {
    fn default() -> Self {
        Fonts::empty()
    }
}

impl Fonts {
    /// An empty catalog, without system fonts.
    pub fn empty() -> Fonts {
        Fonts {
            fcx: FontContext {
                collection: Collection::new(CollectionOptions {
                    shared: false,
                    system_fonts: false,
                }),
                source_cache: SourceCache::default(),
            },
            cjk: HashSet::new(),
        }
    }

    /// Loads a font file (TTF/OTF, variable too) and returns the
    /// family names it brings.
    pub fn load(&mut self, data: Vec<u8>) -> Result<Vec<String>, DesignError> {
        let registered = self.fcx.collection.register_fonts(Blob::from(data), None);
        if registered.is_empty() {
            return Err(DesignError::InvalidFont);
        }
        let mut names = Vec::new();
        for (id, _) in registered {
            if let Some(n) = self.fcx.collection.family_name(id) {
                if !names.iter().any(|x: &String| x == n) {
                    names.push(n.to_string());
                }
            }
        }
        Ok(names)
    }

    /// Loads the emoji font (color) and sets it as the generic emoji
    /// family: `parley` uses it for the emoji the text font does not
    /// have, which is all of them.
    pub fn load_emoji(&mut self, data: Vec<u8>) -> Result<(), DesignError> {
        let mut ids: Vec<FamilyId> = Vec::new();
        for (id, _) in self.fcx.collection.register_fonts(Blob::from(data), None) {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        if ids.is_empty() {
            return Err(DesignError::InvalidFont);
        }
        self.fcx
            .collection
            .set_generic_families(GenericFamily::Emoji, ids.into_iter());
        Ok(())
    }

    /// Sets `families` (already loaded) as fallback for Latin and
    /// Cyrillic: a pack font without "ș", "ł" or the Russian alphabet takes them
    /// from these instead of painting boxes. It only acts on the characters that
    /// the requested font does not have.
    pub fn set_fallbacks(&mut self, families: &[&str]) {
        let ids: Vec<FamilyId> = families
            .iter()
            .filter_map(|f| self.fcx.collection.family_id(f))
            .collect();
        for writing_system in [*b"Latn", *b"Cyrl"] {
            self.fcx.collection.append_fallbacks(
                FallbackKey::new(Script::from_bytes(writing_system), None),
                ids.iter().copied(),
            );
        }
    }

    /// Loads an East Asian font (Noto CJK, downloaded separately) and sets it as
    /// fallback for its writing system and its language: this way the same ideograph comes out with
    /// the Japanese or Chinese form according to the language of the text.
    pub fn load_cjk(
        &mut self,
        data: Vec<u8>,
        writing_system: WritingSystem,
    ) -> Result<(), DesignError> {
        let mut ids: Vec<FamilyId> = Vec::new();
        for (id, _) in self.fcx.collection.register_fonts(Blob::from(data), None) {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        if ids.is_empty() {
            return Err(DesignError::InvalidFont);
        }
        let (locale, script_tags): (&str, &[[u8; 4]]) = match writing_system {
            WritingSystem::Japanese => ("ja", &[*b"Hani", *b"Hira", *b"Kana"]),
            WritingSystem::Korean => ("ko", &[*b"Hang", *b"Hani"]),
            WritingSystem::SimplifiedChinese => ("zh-Hans", &[*b"Hani", *b"Bopo"]),
            WritingSystem::TraditionalChinese => ("zh-Hant", &[*b"Hani", *b"Bopo"]),
            WritingSystem::Latin | WritingSystem::Cyrillic => return Ok(()),
        };
        let language = Language::parse(locale).ok();
        for e in script_tags {
            let script = Script::from_bytes(*e);
            self.fcx.collection.append_fallbacks(
                FallbackKey::new(script, language.as_ref()),
                ids.iter().copied(),
            );
            // Without a language (a lone ideograph on a card in Spanish, for
            // example), the first one loaded.
            self.fcx
                .collection
                .append_fallbacks(FallbackKey::new(script, None), ids.iter().copied());
        }
        self.cjk.insert(writing_system);
        Ok(())
    }

    /// Whether there are fonts to paint `writing_system` (Latin and Cyrillic, always).
    pub fn has_writing_system(&self, writing_system: WritingSystem) -> bool {
        matches!(
            writing_system,
            WritingSystem::Latin | WritingSystem::Cyrillic
        ) || self.cjk.contains(&writing_system)
    }

    /// Whether there is any family with that name.
    pub fn has(&mut self, family: &str) -> bool {
        self.fcx.collection.family_id(family).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_house_font_and_rejects_garbage() {
        let mut l = Fonts::empty();
        let n = l
            .load(include_bytes!("../../assets/fuentes/Caladea-Regular.ttf").to_vec())
            .unwrap();
        assert_eq!(n, vec!["Caladea".to_string()]);
        assert!(l.has("Caladea"));
        assert!(!l.has("Arial"));
        assert_eq!(
            l.load(b"esto no es una letra".to_vec()),
            Err(DesignError::InvalidFont)
        );
    }
}
#[cfg(test)]
mod coverage {
    use skrifa::{FontRef, MetadataProvider};

    /// What Romanian, Polish, Russian and Ukrainian ask for (and everyone's
    /// quotation marks and dashes). The house fonts have it all: they are
    /// the fallback (`Fonts::set_fallbacks`) for those of packs that do not.
    const SAMPLE_TEXT: &str = "șțȘȚăâîĂÂÎąęłśźżćńóĄĘŁŚŹŻĆŃÓ\
        АБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯабвгдеёжзийклмнопрстуфхцчшщъыьэюя\
        іїєґІЇЄҐ’—«»„“”";

    #[test]
    fn house_fonts_cover_romanian_polish_and_cyrillic() {
        for (n, d) in [
            (
                "Spectral-Regular",
                &include_bytes!("../../assets/fuentes/Spectral-Regular.ttf")[..],
            ),
            (
                "Spectral-Italic",
                &include_bytes!("../../assets/fuentes/Spectral-Italic.ttf")[..],
            ),
            (
                "Spectral-SemiBold",
                &include_bytes!("../../assets/fuentes/Spectral-SemiBold.ttf")[..],
            ),
            (
                "Spectral-Bold",
                &include_bytes!("../../assets/fuentes/Spectral-Bold.ttf")[..],
            ),
            (
                "Montserrat",
                &include_bytes!("../../assets/fuentes/Montserrat-Variable.ttf")[..],
            ),
        ] {
            let f = FontRef::new(d).unwrap();
            let missing: String = SAMPLE_TEXT
                .chars()
                .filter(|c| f.charmap().map(*c).is_none())
                .collect();
            assert!(missing.is_empty(), "{n} is missing «{missing}»");
        }
    }
}
