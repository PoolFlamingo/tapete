//! **Letras**: el catálogo de familias que usa el motor. Solo las que se
//! cargan aquí (nunca las del sistema), para que una carta salga igual en
//! cualquier equipo.

use std::collections::HashSet;

use parley::fontique::{
    Blob, Collection, CollectionOptions, FallbackKey, FamilyId, GenericFamily, Language, Script,
    SourceCache,
};
use parley::FontContext;

use super::model::WritingSystem;
use super::DesignError;

/// Las letras cargadas, listas para maquetar.
pub struct Fonts {
    pub(crate) fcx: FontContext,
    /// Las escrituras de Asia oriental con letras cargadas (`cargar_cjk`).
    cjk: HashSet<WritingSystem>,
}

impl Default for Fonts {
    fn default() -> Self {
        Fonts::empty()
    }
}

impl Fonts {
    /// Un catálogo vacío, sin letras del sistema.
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

    /// Carga un fichero de letra (TTF/OTF, también variable) y devuelve los
    /// nombres de familia que trae.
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

    /// Carga la letra de emoji (en color) y la deja como la familia genérica
    /// de emoji: `parley` la usa para los emoji que la letra del texto no
    /// tiene, que es todos.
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

    /// Deja `familias` (ya cargadas) de respaldo para el latín y el
    /// cirílico: una letra de un pack sin «ș», «ł» o el alfabeto ruso los toma
    /// de ellas en vez de pintar cuadrados. Solo actúa en los caracteres que
    /// la letra pedida no tiene.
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

    /// Carga una letra de Asia oriental (Noto CJK, bajada aparte) y la deja de
    /// respaldo de su escritura y su idioma: así el mismo ideograma sale con
    /// la forma japonesa o china según el idioma del texto.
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
            // Sin idioma (un ideograma suelto en una carta en español, por
            // ejemplo), la primera que se cargó.
            self.fcx
                .collection
                .append_fallbacks(FallbackKey::new(script, None), ids.iter().copied());
        }
        self.cjk.insert(writing_system);
        Ok(())
    }

    /// Si hay letras para pintar `escritura` (las latinas y cirílicas, siempre).
    pub fn has_writing_system(&self, writing_system: WritingSystem) -> bool {
        matches!(
            writing_system,
            WritingSystem::Latin | WritingSystem::Cyrillic
        ) || self.cjk.contains(&writing_system)
    }

    /// Si hay alguna familia con ese nombre.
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

    /// Lo que piden el rumano, el polaco, el ruso y el ucraniano (y las
    /// comillas y rayas de todos). Las letras de la casa lo tienen todo: son
    /// el respaldo (`Letras::respaldos`) de las de los packs que no.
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
            assert!(missing.is_empty(), "a {n} le faltan «{missing}»");
        }
    }
}
