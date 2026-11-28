//! **Originales en mi idioma** (E9): en los ajustes de cada jugador de la
//! mesa se puede elegir ver sus cartas con la impresión de Scryfall en el
//! idioma de la interfaz (con la inglesa de respaldo) en vez de sus proxies.
//! Es solo de la pantalla de quien lo pide: no se manda a nadie.
//!
//! Cada carta con vínculo a Scryfall (`OrigenCarta.scryfall_id`) se busca por
//! su set y su número (`CardApi::card_lang`, una petición por carta al ritmo
//! del limitador) y sus caras se bajan a `app_cache_dir/mesa/s/`, donde ya
//! las sirve `pbimg://…/m/s/<id>/<cara>/<ancho>`. Las propias sin vínculo y
//! los tapetes no pasan por aquí.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

use mesa::model::ImageRef;
use serde::Serialize;
use ts_rs::TS;

use crate::error::{AppError, AppResult, ErrorCode};
use crate::scryfall::client::CardApi;
use crate::scryfall::models::ScryCard;

use super::images::{is_scryfall_id, save_scryfall_in, scryfall_path_in};

/// Lo que la pantalla recibe (`mesa://originales`) cuando una carta ya tiene
/// su impresión en el idioma pedido.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TableOriginal {
    /// La carta de la mesa (su impresión de Scryfall).
    pub scryfall_id: String,
    /// El idioma pedido (código de Scryfall).
    #[serde(rename = "idioma")]
    pub language: String,
    /// Sus caras en el idioma pedido o, si no existe, en inglés. Vacío: no
    /// hay otra impresión y la carta se queda como está.
    #[serde(rename = "caras")]
    pub faces: Vec<ImageRef>,
}

/// El código de Scryfall al que se pide cada idioma de la interfaz: los que
/// no tienen cartas impresas (rumano, polaco, neerlandés, ucraniano) piden
/// inglés. `None`: un código que no es de la app.
pub fn card_language_for(code: &str) -> Option<&'static str> {
    Some(match code {
        "es" => "es",
        "en" => "en",
        "fr" => "fr",
        "de" => "de",
        "it" => "it",
        "pt" => "pt",
        "ru" => "ru",
        "ja" => "ja",
        "ko" => "ko",
        "zhs" => "zhs",
        "zht" => "zht",
        "ro" | "pl" | "nl" | "uk" => "en",
        _ => return None,
    })
}

/// La impresión de `carta` en `idioma` o, si no existe, en inglés; con sus
/// caras ya bajadas. `None` si no hay ninguna de las dos (o es la misma
/// carta y no hay nada que cambiar).
pub async fn localize<A: CardApi>(
    api: &A,
    folder: &Path,
    card: &ScryCard,
    language: &str,
) -> AppResult<Option<Vec<ImageRef>>> {
    let mut target = None;
    for lang in [language, "en"] {
        if card.lang == lang {
            target = Some(card.clone());
            break;
        }
        if let Some(c) = api
            .card_lang(&card.set, &card.collector_number, lang)
            .await?
        {
            target = Some(c);
            break;
        }
    }
    let Some(target) = target else {
        return Ok(None);
    };
    if !is_scryfall_id(&target.id) {
        return Err(AppError::new(ErrorCode::InvalidInput));
    }
    let n = if target.is_dfc() { 2 } else { 1 };
    let mut faces = Vec::new();
    for i in 0..n {
        let Some((url, _)) = target.print_url(i) else {
            continue;
        };
        let face = i as u8;
        if !scryfall_path_in(folder, &target.id, face).exists() {
            let bytes = api.download(&url).await?;
            let img = proxy_core::imaging::decode::decode(&bytes)?;
            save_scryfall_in(folder, &target.id, face, &img)?;
        }
        faces.push(ImageRef::Scryfall {
            id: target.id.clone(),
            face,
            url,
        });
    }
    Ok((!faces.is_empty()).then_some(faces))
}

/// Lo que ya se resolvió (o se está resolviendo) en esta sesión de la app,
/// por carta e idioma: pedir lo mismo dos veces no repite peticiones.
#[derive(Debug, Clone)]
enum EntryState {
    InProgress,
    Done(Vec<ImageRef>),
}

static MEMORY: OnceLock<Mutex<BTreeMap<(String, String), EntryState>>> = OnceLock::new();

fn memory() -> std::sync::MutexGuard<'static, BTreeMap<(String, String), EntryState>> {
    match MEMORY.get_or_init(Mutex::default).lock() {
        Ok(g) => g,
        Err(e) => e.into_inner(),
    }
}

/// Qué hacer con una carta que se pide: ya está (se reenvía), se está
/// haciendo (se espera su aviso) o toca resolverla (y se marca en curso).
pub enum Claim {
    Resend(TableOriginal),
    Resolve,
    Wait,
}

pub fn claim(scryfall_id: &str, language: &str) -> Claim {
    let mut m = memory();
    let key = (scryfall_id.to_string(), language.to_string());
    match m.get(&key) {
        Some(EntryState::Done(c)) => Claim::Resend(TableOriginal {
            scryfall_id: key.0,
            language: key.1,
            faces: c.clone(),
        }),
        Some(EntryState::InProgress) => Claim::Wait,
        None => {
            m.insert(key, EntryState::InProgress);
            Claim::Resolve
        }
    }
}

/// Anota el resultado; si falló, se quita la marca para poder reintentar.
pub fn finish(scryfall_id: &str, language: &str, faces: Option<Vec<ImageRef>>) {
    let mut m = memory();
    let key = (scryfall_id.to_string(), language.to_string());
    match faces {
        Some(c) => {
            m.insert(key, EntryState::Done(c));
        }
        None => {
            m.remove(&key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scryfall::models::{Collection, Identifier};
    use serde_json::json;
    use std::sync::Mutex;

    const EN: &str = "11111111-1111-1111-1111-111111111111";
    const ES: &str = "22222222-2222-2222-2222-222222222222";
    const DFC_EN: &str = "33333333-3333-3333-3333-333333333333";

    fn card(v: serde_json::Value) -> ScryCard {
        serde_json::from_value(v).unwrap()
    }

    /// Un Scryfall de mentira: la impresión inglesa y la española de una
    /// carta, y una de dos caras que solo existe en inglés.
    struct Fake {
        cards: Vec<ScryCard>,
        downloads: Mutex<Vec<String>>,
        queries: Mutex<Vec<String>>,
    }

    fn fake() -> Fake {
        let img = |id: &str| json!({"png": format!("https://cards.scryfall.io/{id}.png")});
        Fake {
            cards: vec![
                card(
                    json!({"id":EN,"name":"Sol Ring","lang":"en","set":"cmm","collector_number":"410","layout":"normal","image_uris":img("en")}),
                ),
                card(
                    json!({"id":ES,"name":"Sol Ring","lang":"es","set":"cmm","collector_number":"410","layout":"normal","image_uris":img("es")}),
                ),
                card(
                    json!({"id":DFC_EN,"name":"Delver of Secrets // Insectile Aberration","lang":"en","set":"isd","collector_number":"51","layout":"transform",
                    "card_faces":[{"name":"Delver of Secrets","image_uris":img("d0")},{"name":"Insectile Aberration","image_uris":img("d1")}]}),
                ),
            ],
            downloads: Mutex::default(),
            queries: Mutex::default(),
        }
    }

    impl CardApi for Fake {
        async fn collection(&self, _: &[Identifier]) -> AppResult<Collection> {
            Ok(Collection {
                data: vec![],
                not_found: vec![],
            })
        }
        async fn card(&self, id: &str) -> AppResult<Option<ScryCard>> {
            Ok(self.cards.iter().find(|c| c.id == id).cloned())
        }
        async fn card_lang(&self, set: &str, n: &str, lang: &str) -> AppResult<Option<ScryCard>> {
            self.queries.lock().unwrap().push(lang.to_string());
            Ok(self
                .cards
                .iter()
                .find(|c| c.set == set && c.collector_number == n && c.lang == lang)
                .cloned())
        }
        async fn search(&self, _: &str, _: bool, _: usize) -> AppResult<Vec<ScryCard>> {
            Ok(vec![])
        }
        async fn download(&self, url: &str) -> AppResult<Vec<u8>> {
            self.downloads.lock().unwrap().push(url.to_string());
            let mut png = std::io::Cursor::new(Vec::new());
            image::RgbaImage::from_pixel(8, 11, image::Rgba([200, 30, 30, 255]))
                .write_to(&mut png, image::ImageFormat::Png)
                .unwrap();
            Ok(png.into_inner())
        }
    }

    fn temporary(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("pb-orig-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn id_of(r: &ImageRef) -> &str {
        match r {
            ImageRef::Scryfall { id, .. } => id,
            _ => "",
        }
    }

    #[tokio::test]
    async fn spanish_gets_spanish_printing_downloaded_once() {
        let api = fake();
        let dir = temporary("es");
        let en = api.cards[0].clone();
        let faces = localize(&api, &dir, &en, "es").await.unwrap().unwrap();
        assert_eq!(faces.len(), 1);
        assert_eq!(id_of(&faces[0]), ES);
        assert!(scryfall_path_in(&dir, ES, 0).exists());
        // Otra vez: la imagen ya está, no se baja de nuevo.
        localize(&api, &dir, &en, "es").await.unwrap();
        assert_eq!(api.downloads.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn missing_language_falls_back_to_english() {
        let api = fake();
        let dir = temporary("de");
        // El alemán no existe: la inglesa, que es la propia carta (no se pregunta por ella).
        let en = api.cards[0].clone();
        let faces = localize(&api, &dir, &en, "de").await.unwrap().unwrap();
        assert_eq!(id_of(&faces[0]), EN);
        assert_eq!(*api.queries.lock().unwrap(), vec!["de".to_string()]);
    }

    #[tokio::test]
    async fn double_faced_card_downloads_both() {
        let api = fake();
        let dir = temporary("dfc");
        let d = api.cards[2].clone();
        let faces = localize(&api, &dir, &d, "en").await.unwrap().unwrap();
        assert_eq!(faces.len(), 2);
        assert!(scryfall_path_in(&dir, DFC_EN, 1).exists());
    }

    #[tokio::test]
    async fn with_neither_printing_card_stays_as_is() {
        let api = fake();
        let dir = temporary("nada");
        // Una carta en español que no tiene impresión inglesa ni japonesa.
        let lone_card = card(
            json!({"id":ES,"name":"X","lang":"es","set":"zzz","collector_number":"1","layout":"normal"}),
        );
        assert_eq!(localize(&api, &dir, &lone_card, "ja").await.unwrap(), None);
    }

    #[test]
    fn languages_without_cards_use_english_and_odd_codes_fail() {
        assert_eq!(card_language_for("ro"), Some("en"));
        assert_eq!(card_language_for("zhs"), Some("zhs"));
        assert_eq!(card_language_for("../x"), None);
    }

    #[test]
    fn a_double_request_resolves_once() {
        let id = "44444444-4444-4444-4444-444444444444";
        assert!(matches!(claim(id, "es"), Claim::Resolve));
        assert!(matches!(claim(id, "es"), Claim::Wait));
        // Otro idioma es otra cosa.
        assert!(matches!(claim(id, "fr"), Claim::Resolve));
        finish(id, "es", Some(vec![ImageRef::Generic]));
        assert!(matches!(claim(id, "es"), Claim::Resend(_)));
        // Si falló, se puede reintentar.
        finish(id, "fr", None);
        assert!(matches!(claim(id, "fr"), Claim::Resolve));
    }
}
