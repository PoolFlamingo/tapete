//! La pantalla **Buscar**: consultar cartas sin deck de por medio, como en una
//! app de colección. Monta la consulta de Scryfall con los filtros de la
//! pantalla, pide los resultados por páginas y da la ficha de una carta.

use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;

use crate::commands::cards::{register_thumbnail, summarize, CardSummary};
use crate::error::{AppError, AppResult, ErrorCode};
use crate::scryfall::client::CardApi;
use crate::scryfall::models::{CardFace, Prices, ScryCard};
use crate::state::AppState;

/// Qué significan los colores elegidos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ColorMode {
    /// Lleva al menos estos colores.
    #[serde(rename = "incluye")]
    Includes,
    /// Lleva exactamente estos colores.
    #[serde(rename = "exactos")]
    Exactly,
    /// Su identidad de color cabe en estos (para un comandante).
    #[serde(rename = "identidad")]
    Identity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CostComparator {
    #[serde(rename = "igual")]
    Equal,
    #[serde(rename = "minimo")]
    Minimum,
    #[serde(rename = "maximo")]
    Maximum,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CostFilter {
    #[serde(rename = "comparador")]
    pub comparator: CostComparator,
    #[serde(rename = "valor")]
    pub value: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CardSort {
    #[serde(rename = "nombre")]
    Name,
    #[serde(rename = "fecha")]
    Date,
    #[serde(rename = "coste")]
    Cost,
    #[serde(rename = "rareza")]
    Rarity,
    #[serde(rename = "fuerza")]
    Power,
    Eur,
    Usd,
}

impl CardSort {
    fn for_scryfall(self) -> &'static str {
        match self {
            CardSort::Name => "name",
            CardSort::Date => "released",
            CardSort::Cost => "cmc",
            CardSort::Rarity => "rarity",
            CardSort::Power => "power",
            CardSort::Eur => "eur",
            CardSort::Usd => "usd",
        }
    }
}

/// Cuántas veces sale cada carta en los resultados.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CardUniqueness {
    #[serde(rename = "cartas")]
    Cards,
    #[serde(rename = "arte")]
    Art,
    #[serde(rename = "impresiones")]
    Printings,
}

impl CardUniqueness {
    fn for_scryfall(self) -> &'static str {
        match self {
            CardUniqueness::Cards => "cards",
            CardUniqueness::Art => "art",
            CardUniqueness::Printings => "prints",
        }
    }
}

/// Lo que se ha pedido en la pantalla.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CardFilters {
    /// Un nombre o la sintaxis de Scryfall.
    #[serde(rename = "texto")]
    pub text: String,
    /// `texto` es el nombre exacto de una carta (elegido en las sugerencias).
    #[serde(rename = "exacto")]
    pub exact: bool,
    /// De `w`, `u`, `b`, `r`, `g` y `c` (incolora).
    #[serde(rename = "colores")]
    pub colors: Vec<String>,
    #[serde(rename = "modoColores")]
    pub color_mode: ColorMode,
    #[serde(rename = "tipo")]
    pub kind: Option<String>,
    #[serde(rename = "rarezas")]
    pub rarities: Vec<String>,
    #[serde(rename = "formato")]
    pub format: Option<String>,
    #[serde(rename = "coste")]
    pub cost: Option<CostFilter>,
    pub set: Option<String>,
    #[serde(rename = "idioma")]
    pub language: Option<String>,
    #[serde(rename = "orden")]
    pub order: CardSort,
    #[serde(rename = "descendente")]
    pub descending: bool,
    #[serde(rename = "unicas")]
    pub uniqueness: CardUniqueness,
}

/// Solo lo que puede ir en un filtro: que un valor no cuele otra consulta.
fn only_alphanumeric(s: &str) -> String {
    s.chars().filter(char::is_ascii_alphanumeric).collect()
}

fn color_filter(colors: &[String], mode: ColorMode) -> Option<String> {
    let mut letters = String::new();
    for letter in ["w", "u", "b", "r", "g"] {
        if colors.iter().any(|c| c == letter) {
            letters.push_str(letter);
        }
    }
    // Incolora con colores no existe: mandan los colores.
    if letters.is_empty() {
        if !colors.iter().any(|c| c == "c") {
            return None;
        }
        letters.push('c');
    }
    Some(match mode {
        ColorMode::Includes if letters == "c" => "c=c".to_string(),
        ColorMode::Includes => format!("c>={letters}"),
        ColorMode::Exactly => format!("c={letters}"),
        ColorMode::Identity => format!("id<={letters}"),
    })
}

/// La consulta de Scryfall. Vacía si no se ha pedido nada.
fn build_query(f: &CardFilters) -> String {
    let mut parts: Vec<String> = Vec::new();
    let text = f.text.trim();
    if !text.is_empty() {
        parts.push(if f.exact {
            format!("!\"{}\"", text.replace('"', ""))
        } else {
            text.to_string()
        });
    }
    parts.extend(color_filter(&f.colors, f.color_mode));
    if let Some(kind) = f.kind.as_deref().map(only_alphanumeric) {
        if !kind.is_empty() {
            parts.push(format!("t:{kind}"));
        }
    }
    let rarities: Vec<String> = f
        .rarities
        .iter()
        .map(|r| only_alphanumeric(r))
        .filter(|r| !r.is_empty())
        .map(|r| format!("r:{r}"))
        .collect();
    match rarities.len() {
        0 => {}
        1 => parts.extend(rarities),
        _ => parts.push(format!("({})", rarities.join(" or "))),
    }
    if let Some(format) = f.format.as_deref().map(only_alphanumeric) {
        if !format.is_empty() {
            parts.push(format!("f:{format}"));
        }
    }
    if let Some(cost) = f.cost {
        let sign = match cost.comparator {
            CostComparator::Equal => "=",
            CostComparator::Minimum => ">=",
            CostComparator::Maximum => "<=",
        };
        parts.push(format!("cmc{sign}{}", cost.value));
    }
    if let Some(set) = f.set.as_deref().map(only_alphanumeric) {
        if !set.is_empty() {
            parts.push(format!("e:{set}"));
        }
    }
    if let Some(language) = f.language.as_deref().map(only_alphanumeric) {
        if !language.is_empty() {
            parts.push(format!("lang:{language}"));
        }
    }
    parts.join(" ")
}

/// Los parámetros de `/cards/search` que no son la consulta.
///
/// `include_multilingual` es lo que hace que «rayo» encuentre el nombre impreso
/// en español; sin idioma, las cartas siguen saliendo en inglés. Con todas las
/// impresiones y sin idioma se quita: serían todas en todos los idiomas.
fn query_params(f: &CardFilters) -> Vec<(&'static str, &'static str)> {
    let mut extra = vec![
        ("order", f.order.for_scryfall()),
        ("dir", if f.descending { "desc" } else { "asc" }),
        ("unique", f.uniqueness.for_scryfall()),
    ];
    if f.uniqueness != CardUniqueness::Printings || f.language.is_some() {
        extra.push(("include_multilingual", "true"));
    }
    extra
}

/// Una página de resultados.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CardPage {
    #[serde(rename = "cartas")]
    pub cards: Vec<CardSummary>,
    /// Cuántas hay en total, no solo en esta página.
    pub total: u32,
    #[serde(rename = "hayMas")]
    pub has_more: bool,
}

/// Busca cartas; `pagina` empieza en 1 (Scryfall da hasta 175 por página). Sin
/// resultados no es un error.
#[tauri::command]
pub async fn search_cards_page(
    state: State<'_, AppState>,
    filters: CardFilters,
    page: u32,
) -> AppResult<CardPage> {
    let q = build_query(&filters);
    if q.is_empty() {
        return Ok(CardPage {
            cards: Vec::new(),
            total: 0,
            has_more: false,
        });
    }
    let p = state
        .scryfall
        .search_page(&q, &query_params(&filters), page.max(1))
        .await?;
    Ok(CardPage {
        total: p.total_cards,
        has_more: p.has_more,
        cards: summarize(&state, p.data),
    })
}

/// Una cara de la ficha. `imagen` es la huella del protocolo (`/t/<huella>`).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CardDetailsFace {
    #[serde(rename = "nombre")]
    pub name: String,
    #[serde(rename = "nombreImpreso")]
    pub printed_name: Option<String>,
    #[serde(rename = "coste")]
    pub cost: Option<String>,
    #[serde(rename = "tipo")]
    pub kind: Option<String>,
    #[serde(rename = "tipoImpreso")]
    pub printed_type: Option<String>,
    #[serde(rename = "texto")]
    pub text: Option<String>,
    #[serde(rename = "textoImpreso")]
    pub printed_text: Option<String>,
    #[serde(rename = "ambientacion")]
    pub flavor_text: Option<String>,
    #[serde(rename = "fuerza")]
    pub power: Option<String>,
    #[serde(rename = "resistencia")]
    pub toughness: Option<String>,
    #[serde(rename = "lealtad")]
    pub loyalty: Option<String>,
    #[serde(rename = "defensa")]
    pub defense: Option<String>,
    #[serde(rename = "artista")]
    pub artist: Option<String>,
    #[serde(rename = "imagen")]
    pub image: Option<String>,
}

/// Si una carta es legal en un formato (`legal`, `not_legal`, `restricted`, `banned`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CardDetailsLegality {
    #[serde(rename = "formato")]
    pub format: String,
    #[serde(rename = "estado")]
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CardDetailsPrices {
    pub eur: Option<String>,
    pub eur_foil: Option<String>,
    pub usd: Option<String>,
    pub usd_foil: Option<String>,
}

/// Todo lo que se enseña de una carta.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CardDetails {
    pub id: String,
    #[serde(rename = "nombre")]
    pub name: String,
    #[serde(rename = "nombreImpreso")]
    pub printed_name: Option<String>,
    #[serde(rename = "idioma")]
    pub language: String,
    pub set: String,
    #[serde(rename = "setNombre")]
    pub set_name: String,
    #[serde(rename = "numero")]
    pub number: String,
    #[serde(rename = "rareza")]
    pub rarity: Option<String>,
    #[serde(rename = "fecha")]
    pub date: Option<String>,
    /// Hay una imagen por cara y se le puede dar la vuelta.
    #[serde(rename = "dobleCara")]
    pub double_faced: bool,
    #[serde(rename = "caras")]
    pub faces: Vec<CardDetailsFace>,
    #[serde(rename = "legalidades")]
    pub legalities: Vec<CardDetailsLegality>,
    #[serde(rename = "precios")]
    pub prices: CardDetailsPrices,
}

/// Los formatos de la ficha, en este orden (Scryfall da muchos más).
const DETAILS_FORMATS: [&str; 10] = [
    "standard",
    "pioneer",
    "modern",
    "legacy",
    "vintage",
    "commander",
    "oathbreaker",
    "brawl",
    "historic",
    "pauper",
];

fn non_empty(s: Option<&String>) -> Option<String> {
    s.filter(|s| !s.is_empty()).cloned()
}

fn face_of(
    f: &CardFace,
    shared_image: Option<&String>,
    register: &mut impl FnMut(&str) -> String,
) -> CardDetailsFace {
    let own = f
        .image_uris
        .as_ref()
        .and_then(|u| u.normal.as_ref().or(u.small.as_ref()));
    CardDetailsFace {
        name: f.name.clone(),
        printed_name: non_empty(f.printed_name.as_ref()),
        cost: non_empty(f.mana_cost.as_ref()),
        kind: non_empty(f.type_line.as_ref()),
        printed_type: non_empty(f.printed_type_line.as_ref()),
        text: non_empty(f.oracle_text.as_ref()),
        printed_text: non_empty(f.printed_text.as_ref()),
        flavor_text: non_empty(f.flavor_text.as_ref()),
        power: non_empty(f.power.as_ref()),
        toughness: non_empty(f.toughness.as_ref()),
        loyalty: non_empty(f.loyalty.as_ref()),
        defense: non_empty(f.defense.as_ref()),
        artist: non_empty(f.artist.as_ref()),
        image: own.or(shared_image).map(|u| register(u)),
    }
}

/// La ficha de una carta. Las partidas y las de aventura llevan sus caras
/// (cada una con su texto) y una sola imagen; las de doble cara, una por cara.
fn details_of(c: ScryCard, register: &mut impl FnMut(&str) -> String) -> CardDetails {
    let shared_image = c
        .image_uris
        .as_ref()
        .and_then(|u| u.normal.as_ref().or(u.small.as_ref()));
    let faces = if c.card_faces.is_empty() {
        vec![CardDetailsFace {
            name: c.name.clone(),
            printed_name: non_empty(c.printed_name.as_ref()),
            cost: non_empty(c.mana_cost.as_ref()),
            kind: non_empty(c.type_line.as_ref()),
            printed_type: non_empty(c.printed_type_line.as_ref()),
            text: non_empty(c.oracle_text.as_ref()),
            printed_text: non_empty(c.printed_text.as_ref()),
            flavor_text: non_empty(c.flavor_text.as_ref()),
            power: non_empty(c.power.as_ref()),
            toughness: non_empty(c.toughness.as_ref()),
            loyalty: non_empty(c.loyalty.as_ref()),
            defense: non_empty(c.defense.as_ref()),
            artist: non_empty(c.artist.as_ref()),
            image: shared_image.map(|u| register(u)),
        }]
    } else {
        c.card_faces
            .iter()
            .map(|f| {
                let mut face = face_of(f, shared_image, register);
                // En una carta partida Scryfall suele dar el artista solo arriba.
                face.artist = face.artist.or_else(|| non_empty(c.artist.as_ref()));
                face
            })
            .collect()
    };
    let legalities = DETAILS_FORMATS
        .iter()
        .filter_map(|&format| {
            c.legalities
                .get(format)
                .map(|app_state| CardDetailsLegality {
                    format: format.to_string(),
                    status: app_state.clone(),
                })
        })
        .collect();
    CardDetails {
        double_faced: c.is_dfc(),
        id: c.id,
        name: c.name,
        printed_name: c.printed_name,
        language: c.lang,
        set: c.set,
        set_name: c.set_name,
        number: c.collector_number,
        rarity: c.rarity,
        date: c.released_at,
        faces,
        legalities,
        prices: CardDetailsPrices {
            eur: c.prices.eur,
            eur_foil: c.prices.eur_foil,
            usd: c.prices.usd,
            usd_foil: c.prices.usd_foil,
        },
    }
}

fn without_prices(p: &Prices) -> bool {
    p.eur.is_none() && p.eur_foil.is_none() && p.usd.is_none() && p.usd_foil.is_none()
}

/// La ficha de una impresión. Scryfall no da precio a las que no están en
/// inglés: llevan el de la misma impresión en inglés, como en las estadísticas.
#[tauri::command]
pub async fn search_card_details(state: State<'_, AppState>, id: String) -> AppResult<CardDetails> {
    let mut c = state
        .scryfall
        .card(&id)
        .await?
        .ok_or_else(|| AppError::new(ErrorCode::NotFound).with("carta", &id))?;
    if c.lang != "en" && without_prices(&c.prices) {
        // Sin precio se puede ver igual la ficha: un fallo aquí no la tira.
        if let Ok(Some(english_card)) = state
            .scryfall
            .card_lang(&c.set, &c.collector_number, "en")
            .await
        {
            c.prices = english_card.prices;
        }
    }
    Ok(details_of(c, &mut |url| register_thumbnail(&state, url)))
}

/// Una aclaración de reglas (Scryfall solo las tiene en inglés).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CardRuling {
    #[serde(rename = "fecha")]
    pub date: String,
    #[serde(rename = "texto")]
    pub text: String,
}

/// Las aclaraciones de reglas de una carta.
#[tauri::command]
pub async fn search_card_rulings(
    state: State<'_, AppState>,
    id: String,
) -> AppResult<Vec<CardRuling>> {
    Ok(state
        .scryfall
        .rulings(&id)
        .await?
        .into_iter()
        .map(|a| CardRuling {
            date: a.published_at,
            text: a.comment,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filters() -> CardFilters {
        CardFilters {
            text: String::new(),
            exact: false,
            colors: Vec::new(),
            color_mode: ColorMode::Includes,
            kind: None,
            rarities: Vec::new(),
            format: None,
            cost: None,
            set: None,
            language: None,
            order: CardSort::Name,
            descending: false,
            uniqueness: CardUniqueness::Cards,
        }
    }

    #[test]
    fn no_request_means_no_query() {
        let mut f = filters();
        f.text = "   ".into();
        f.kind = Some(String::new());
        assert_eq!(build_query(&f), "");
    }

    #[test]
    fn text_goes_as_is_and_exact_in_quotes() {
        let mut f = filters();
        f.text = " t:dragon c:r ".into();
        assert_eq!(build_query(&f), "t:dragon c:r");
        f.text = "Sol \"Ring".into();
        f.exact = true;
        assert_eq!(build_query(&f), "!\"Sol Ring\"");
    }

    #[test]
    fn colors_by_mode() {
        let colors = vec!["r".to_string(), "w".to_string()];
        assert_eq!(
            color_filter(&colors, ColorMode::Includes).as_deref(),
            Some("c>=wr")
        );
        assert_eq!(
            color_filter(&colors, ColorMode::Exactly).as_deref(),
            Some("c=wr")
        );
        assert_eq!(
            color_filter(&colors, ColorMode::Identity).as_deref(),
            Some("id<=wr")
        );
        let colorless = vec!["c".to_string()];
        assert_eq!(
            color_filter(&colorless, ColorMode::Includes).as_deref(),
            Some("c=c")
        );
        assert_eq!(
            color_filter(&colorless, ColorMode::Identity).as_deref(),
            Some("id<=c")
        );
        // Incolora con colores: mandan los colores.
        let blend = vec!["c".to_string(), "g".to_string()];
        assert_eq!(
            color_filter(&blend, ColorMode::Exactly).as_deref(),
            Some("c=g")
        );
        assert_eq!(color_filter(&[], ColorMode::Exactly), None);
    }

    #[test]
    fn all_filters_are_combined() {
        let f = CardFilters {
            text: "bolt".into(),
            colors: vec!["r".into()],
            kind: Some("instant".into()),
            rarities: vec!["common".into(), "rare".into()],
            format: Some("modern".into()),
            cost: Some(CostFilter {
                comparator: CostComparator::Maximum,
                value: 2,
            }),
            set: Some("MH3".into()),
            language: Some("es".into()),
            ..filters()
        };
        assert_eq!(
            build_query(&f),
            "bolt c>=r t:instant (r:common or r:rare) f:modern cmc<=2 e:MH3 lang:es"
        );
    }

    #[test]
    fn a_filter_cannot_inject_another_query() {
        let f = CardFilters {
            kind: Some("land or t:goblin".into()),
            rarities: vec!["rare)".into()],
            format: Some("modern -f:legacy".into()),
            set: Some("mh3 c:r".into()),
            language: Some("es\"".into()),
            ..filters()
        };
        assert_eq!(
            build_query(&f),
            "t:landortgoblin r:rare f:modernflegacy e:mh3cr lang:es"
        );
    }

    #[test]
    fn multilingual_except_all_printings_without_language() {
        let mut f = filters();
        assert!(query_params(&f).contains(&("include_multilingual", "true")));
        assert!(query_params(&f).contains(&("unique", "cards")));
        f.uniqueness = CardUniqueness::Printings;
        assert!(!query_params(&f).contains(&("include_multilingual", "true")));
        f.language = Some("es".into());
        assert!(query_params(&f).contains(&("include_multilingual", "true")));
        f.order = CardSort::Eur;
        f.descending = true;
        assert!(query_params(&f).contains(&("order", "eur")));
        assert!(query_params(&f).contains(&("dir", "desc")));
    }

    fn details_json(v: serde_json::Value) -> CardDetails {
        let c: ScryCard = serde_json::from_value(v).unwrap();
        details_of(c, &mut |url: &str| format!("h:{url}"))
    }

    #[test]
    fn a_normal_card_has_one_face() {
        let f = details_json(serde_json::json!({
            "id": "x", "name": "Sol Ring", "lang": "en", "rarity": "uncommon",
            "mana_cost": "{1}", "type_line": "Artifact", "oracle_text": "{T}: Add {C}{C}.",
            "artist": "Mike Bierek",
            "image_uris": { "normal": "https://i/n.jpg" },
            "legalities": { "commander": "legal", "modern": "not_legal", "penny": "legal", "vintage": "restricted" },
            "prices": { "eur": "1.50", "usd": null },
        }));
        assert!(!f.double_faced);
        assert_eq!(f.faces.len(), 1);
        assert_eq!(f.faces[0].cost.as_deref(), Some("{1}"));
        assert_eq!(f.faces[0].artist.as_deref(), Some("Mike Bierek"));
        assert_eq!(f.faces[0].image.as_deref(), Some("h:https://i/n.jpg"));
        assert_eq!(f.prices.eur.as_deref(), Some("1.50"));
        assert_eq!(f.prices.usd, None);
        // En el orden fijo y sin los formatos que la ficha no enseña.
        let names: Vec<&str> = f.legalities.iter().map(|l| l.format.as_str()).collect();
        assert_eq!(names, ["modern", "vintage", "commander"]);
    }

    #[test]
    fn double_faced_has_one_image_per_face() {
        let f = details_json(serde_json::json!({
            "id": "x", "name": "A // B", "layout": "transform",
            "card_faces": [
                { "name": "A", "power": "1", "toughness": "2", "image_uris": { "normal": "https://i/a.jpg" } },
                { "name": "B", "loyalty": "3", "image_uris": { "normal": "https://i/b.jpg" } },
            ],
        }));
        assert!(f.double_faced);
        assert_eq!(f.faces[0].image.as_deref(), Some("h:https://i/a.jpg"));
        assert_eq!(f.faces[0].power.as_deref(), Some("1"));
        assert_eq!(f.faces[1].image.as_deref(), Some("h:https://i/b.jpg"));
        assert_eq!(f.faces[1].loyalty.as_deref(), Some("3"));
    }

    #[test]
    fn split_card_shares_image_and_keeps_texts() {
        let c: ScryCard =
            serde_json::from_str(include_str!("../scryfall/fixtures/dusk-dawn-es.json")).unwrap();
        let f = details_of(c, &mut |url: &str| url.to_string());
        assert!(!f.double_faced);
        assert_eq!(f.faces.len(), 2);
        assert_eq!(f.faces[1].printed_name.as_deref(), Some("Alba"));
        assert_eq!(f.faces[1].printed_type.as_deref(), Some("Conjuro"));
        assert_eq!(f.faces[1].artist.as_deref(), Some("Noah Bradley"));
        assert!(f.faces[0].image.is_some());
        assert_eq!(f.faces[0].image, f.faces[1].image);
    }
}
