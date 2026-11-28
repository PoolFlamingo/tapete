//! **Borrador de un diseño** a partir de la carta de Scryfall.
//!
//! El inglés sale del Oracle (Scryfall lo trae en cualquier impresión) y cada
//! otro idioma, de la impresión en ese idioma: la misma si la carta del deck
//! ya lo está; si no, la más reciente; si no, la del mismo set y número. Sin
//! ninguna, el Oracle con el aviso `sinTextoOficial`. El español se baja
//! siempre (como antes de haber más idiomas); los demás, solo el idioma de
//! diseño del deck (`anadir_idioma`). Rumano, polaco, neerlandés y ucraniano
//! no tienen cartas: no se busca nada y la línea de tipo sale de las tablas.

use proxy_core::design::draft::{next_number, translated_type_line};
use proxy_core::design::model::*;
use proxy_core::design::structure::clean;
use proxy_core::model::{CardSource, CardSourceKind, DeckCard, ExternalRef};

use crate::error::{AppError, AppResult, ErrorCode};
use crate::scryfall::cache;
use crate::scryfall::client::CardApi;
use crate::scryfall::models::{CardFace, ScryCard};
use crate::store::db::Db;

use super::translation::translate_type_line;

/// Layouts cuyas caras se diseñan por separado (las de `card_faces`).
fn has_separate_faces(layout: &str) -> bool {
    matches!(
        layout,
        "split"
            | "flip"
            | "transform"
            | "modal_dfc"
            | "adventure"
            | "prepare"
            | "meld"
            | "battle"
            | "double_faced_token"
            | "reversible_card"
    )
}

/// La carta de Scryfall vinculada a una del deck.
pub fn linked_scryfall_id(c: &DeckCard) -> Option<&str> {
    match &c.source {
        CardSource::Scryfall { scryfall_id } | CardSource::Token { scryfall_id } => {
            Some(scryfall_id)
        }
        CardSource::Custom { scryfall_id, .. } => scryfall_id.as_deref(),
        CardSource::Blank => None,
    }
}

/// La carta de otra fuente vinculada a una propia del deck que no tiene una
/// de Scryfall (una ficha de Cockatrice).
pub fn external_ref(c: &DeckCard) -> Option<&ExternalRef> {
    match &c.source {
        CardSource::Custom {
            scryfall_id: None,
            external,
        } => external.as_ref(),
        _ => None,
    }
}

/// La instantánea de una ficha de Cockatrice (Scryfall no la tiene): su
/// nombre, tipo, texto y F/R en inglés, con el español y los demás idiomas
/// marcados como sin texto oficial (avisa y se escriben a mano).
pub fn cockatrice_data(
    f: &crate::sources::cockatrice::CockatriceToken,
    lang: DesignLang,
    now: i64,
) -> CardData {
    let (power, toughness) = match f.pt.as_deref().and_then(|fr| fr.split_once('/')) {
        Some((p, t)) => (Some(p.trim().to_string()), Some(t.trim().to_string())),
        None => (None, None),
    };
    let colors: Vec<String> = f
        .colors
        .chars()
        .filter(|c| "WUBRG".contains(*c))
        .map(String::from)
        .collect();
    let en = ScryCard {
        name: f.name.clone(),
        lang: "en".into(),
        set: f
            .images
            .first()
            .map(|(s, _)| s.to_lowercase())
            .unwrap_or_default(),
        layout: "token".into(),
        type_line: Some(f.type_line()),
        oracle_text: Some(f.text.clone()),
        rarity: Some("common".into()),
        colors: colors.clone(),
        color_identity: colors,
        power,
        toughness,
        ..ScryCard::default()
    };
    let mut d = data_of(&en, None, now);
    // Sin texto, tampoco le falta el español.
    d.textless_es = !f.text.trim().is_empty();
    if !matches!(lang, DesignLang::Es | DesignLang::En) {
        add_language(&mut d, &en, lang, None);
    }
    d.scryfall_id = String::new();
    d.external = Some(ExternalRef {
        source: CardSourceKind::Cockatrice,
        id: f.id.clone(),
    });
    d
}

/// La carta con los campos del editor: de la caché si los tiene; si no, se
/// pide otra vez y se guarda.
pub async fn full_card<A: CardApi>(db: &Db, api: &A, id: &str) -> AppResult<ScryCard> {
    if let Some((c, _)) = cache::read(db, id)? {
        if c.complete_for_design() {
            return Ok(c);
        }
    }
    let c = api
        .card(id)
        .await?
        .ok_or_else(|| AppError::new(ErrorCode::NotFound).with("carta", id))?;
    cache::save(db, &c)?;
    Ok(c)
}

/// La impresión española de una carta (`impresion` en español).
pub async fn spanish_printing<A: CardApi>(
    db: &Db,
    api: &A,
    c: &ScryCard,
) -> AppResult<Option<ScryCard>> {
    printing(db, api, c, DesignLang::Es).await
}

/// La impresión de una carta en `lang`, si existe: la de la propia carta si
/// ya está en ese idioma; si no, **la más reciente** (el texto vigente, que
/// en las reediciones corrige plantillas viejas); si no, la del mismo set y
/// número. Si esa impresión no trae la línea de tipo (Scryfall se la deja en
/// blanco en algunas), se toma la de otra carta del idioma con el mismo tipo
/// en inglés, para que no salga «Land» en una carta en español. En inglés y
/// en los idiomas sin cartas impresas no hay nada que buscar.
pub async fn printing<A: CardApi>(
    db: &Db,
    api: &A,
    c: &ScryCard,
    lang: DesignLang,
) -> AppResult<Option<ScryCard>> {
    if lang == DesignLang::En || !lang.has_printed_cards() {
        return Ok(None);
    }
    let mut p = find_printing(db, api, c, lang.code()).await?;
    if let Some(e) = p.as_mut() {
        complete_type_line(api, c, e, lang.code()).await;
    }
    Ok(p)
}

/// Rellena en `es` (la impresión en el idioma `codigo`) las líneas de tipo
/// que le faltan. Sin red o sin otra carta con ese tipo, se queda como
/// estaba (luego se prueba con las tablas sin red; si no, el inglés).
async fn complete_type_line<A: CardApi>(api: &A, en: &ScryCard, es: &mut ScryCard, code: &str) {
    if es.card_faces.is_empty() {
        if es.printed_type_line.is_none() {
            if let Some(kind) = en.type_line.as_deref() {
                es.printed_type_line = translate_type_line(api, kind, code).await.ok().flatten();
            }
        }
        return;
    }
    for (i, face) in es.card_faces.iter_mut().enumerate() {
        if face.printed_type_line.is_some() {
            continue;
        }
        let kind = en
            .card_faces
            .get(i)
            .and_then(|f| f.type_line.as_deref())
            .or(en.type_line.as_deref());
        if let Some(kind) = kind {
            face.printed_type_line = translate_type_line(api, kind, code).await.ok().flatten();
        }
    }
}

async fn find_printing<A: CardApi>(
    db: &Db,
    api: &A,
    c: &ScryCard,
    code: &str,
) -> AppResult<Option<ScryCard>> {
    if c.lang == code {
        return Ok(Some(c.clone()));
    }
    if let Some(oracle) = &c.oracle_id {
        let mut all = api
            .search(&format!("oracleid:{oracle} lang:{code}"), true, 60)
            .await
            .unwrap_or_default();
        all.retain(|e| e.lang == code && has_printed_text(e));
        all.sort_by(|a, b| b.released_at.cmp(&a.released_at));
        if let Some(e) = all.into_iter().next() {
            cache::save(db, &e)?;
            return Ok(Some(e));
        }
    }
    if let Some((e, _)) = cache::read_printing(db, &c.set, &c.collector_number, code)? {
        if e.complete_for_design() {
            return Ok(Some(e));
        }
    }
    let e = api.card_lang(&c.set, &c.collector_number, code).await?;
    if let Some(e) = &e {
        cache::save(db, e)?;
    }
    Ok(e)
}

fn has_printed_text(c: &ScryCard) -> bool {
    c.printed_text.is_some()
        || c.card_faces.iter().any(|f| f.printed_text.is_some())
        || c.printed_type_line.is_some()
}

/// Línea de tipo, reglas y nombre impresos de una cara (o de la carta, con
/// `i = None`) en una impresión.
fn printed_fields(
    p: Option<&ScryCard>,
    i: Option<usize>,
) -> (Option<String>, Option<String>, Option<String>) {
    match (p, i) {
        (Some(p), Some(i)) => {
            let f = p.card_faces.get(i);
            (
                f.and_then(|f| f.printed_type_line.clone()),
                f.and_then(|f| f.printed_text.as_deref().map(clean)),
                // Alguna impresión trae en cada cara el nombre de la carta
                // entera («Dusk // Dawn»): ese no vale para la cara.
                f.and_then(|f| f.printed_name.clone())
                    .filter(|n| !n.contains(" // ")),
            )
        }
        (Some(p), None) => (
            p.printed_type_line.clone(),
            p.printed_text.as_deref().map(clean),
            p.printed_name.clone(),
        ),
        (None, _) => (None, None, None),
    }
}

fn face_of(en: &ScryCard, es: Option<&ScryCard>, i: Option<usize>) -> FaceData {
    let fe: Option<&CardFace> = i.and_then(|i| en.card_faces.get(i));
    let o = |a: Option<&String>, b: Option<&String>| a.or(b).cloned();
    let name = fe.map_or(en.name.clone(), |f| f.name.clone());
    let type_en =
        o(fe.and_then(|f| f.type_line.as_ref()), en.type_line.as_ref()).unwrap_or_default();
    let rules_en = match fe {
        Some(f) => f.oracle_text.clone().unwrap_or_default(),
        None => en.oracle_text.clone().unwrap_or_default(),
    };
    let (type_es, rules_es, spanish_name) = printed_fields(es, i);
    let colors = fe
        .map(|f| f.colors.clone())
        .filter(|c| !c.is_empty())
        .unwrap_or_else(|| en.colors.clone());
    FaceData {
        name,
        // Las caras traen su coste (la de detrás de una transformable, vacío);
        // las cartas de una cara, el de arriba.
        mana_cost: match fe {
            Some(f) => f.mana_cost.clone().unwrap_or_default(),
            None => en.mana_cost.clone().unwrap_or_default(),
        },
        type_line: ByLang {
            es: type_es
                .or_else(|| translated_type_line(&type_en, DesignLang::Es))
                .unwrap_or_else(|| type_en.clone()),
            en: type_en,
            others: Default::default(),
        },
        rules: ByLang {
            // Una carta sin texto (una tierra básica) tampoco lo tiene en español.
            es: rules_es.unwrap_or_else(|| rules_en.clone()),
            en: rules_en,
            others: Default::default(),
        },
        printed_name_es: spanish_name,
        printed_names: Default::default(),
        colors,
        power: o(fe.and_then(|f| f.power.as_ref()), en.power.as_ref()),
        toughness: o(fe.and_then(|f| f.toughness.as_ref()), en.toughness.as_ref()),
        loyalty: o(fe.and_then(|f| f.loyalty.as_ref()), en.loyalty.as_ref()),
        defense: o(fe.and_then(|f| f.defense.as_ref()), en.defense.as_ref()),
    }
}

/// La instantánea mecánica.
pub fn data_of(en: &ScryCard, es: Option<&ScryCard>, now: i64) -> CardData {
    let faces = if has_separate_faces(&en.layout) && en.card_faces.len() >= 2 {
        let mut faces: Vec<FaceData> = (0..en.card_faces.len())
            .map(|i| face_of(en, es, Some(i)))
            .collect();
        if en.layout == "modal_dfc" {
            strip_mdfc_tab(&mut faces);
        }
        faces
    } else {
        vec![face_of(en, es, None)]
    };
    let missing_es = match es {
        None => true,
        Some(e) => !has_printed_text(e) && !en.oracle_text.as_deref().unwrap_or("").is_empty(),
    };
    CardData {
        scryfall_id: en.id.clone(),
        oracle_id: en.oracle_id.clone(),
        layout: en.layout.clone(),
        keywords: en.keywords.clone().unwrap_or_default(),
        rarity: en.rarity.clone().unwrap_or_else(|| "common".into()),
        frame_effects: en.frame_effects.clone(),
        colors: en.colors.clone(),
        color_identity: en.color_identity.clone(),
        cmc: en.cmc.unwrap_or(0.0),
        set: en.set.clone(),
        collector_number: en.collector_number.clone(),
        artist: en
            .artist
            .clone()
            .or_else(|| en.card_faces.first().and_then(|f| f.artist.clone())),
        faces,
        textless_es: missing_es,
        textless: Vec::new(),
        oversized: en.oversized.unwrap_or(false),
        hand_modifier: en.hand_modifier.clone(),
        life_modifier: en.life_modifier.clone(),
        meld_top: None,
        external: None,
        fetched_at: now,
    }
}

/// Las impresiones de las MDFC traen al final de cada cara la pestaña de la
/// otra («Tierra / {T}: Agrega {R}.»); el motor ya la pinta.
fn strip_mdfc_tab(faces: &mut [FaceData]) {
    strip_mdfc_tab_in(faces, DesignLang::Es);
}

fn strip_mdfc_tab_in(faces: &mut [FaceData], lang: DesignLang) {
    let types: Vec<String> = faces
        .iter()
        .map(|c| c.type_line.get(lang).clone())
        .collect();
    for (i, c) in faces.iter_mut().enumerate() {
        let Some(other) = types.get(1 - i.min(1)) else {
            continue;
        };
        if !c.rules.has(lang) {
            continue;
        }
        let rules = c.rules.get(lang).clone();
        let lines: Vec<&str> = rules.lines().collect();
        if let Some(j) = lines.iter().position(|l| l.trim() == other.trim()) {
            if j > 0 {
                *c.rules.get_mut(lang) = lines[..j].join("\n");
            }
        }
    }
}

/// Añade a la instantánea los textos de `lang` (ni español ni inglés, que
/// hace `datos`) de la impresión `p` en ese idioma. Sin impresión, el
/// idioma queda marcado como sin texto (cae al Oracle) y la línea de tipo
/// sale de las tablas sin red, si se sabe. La carta fundida de un meld (la
/// segunda cara) se queda con el inglés.
pub fn add_language(d: &mut CardData, en: &ScryCard, lang: DesignLang, p: Option<&ScryCard>) {
    if matches!(lang, DesignLang::Es | DesignLang::En) {
        return;
    }
    let indices: Vec<Option<usize>> = if has_separate_faces(&en.layout) && en.card_faces.len() >= 2
    {
        (0..en.card_faces.len()).map(Some).collect()
    } else {
        vec![None]
    };
    for (k, i) in indices.into_iter().enumerate() {
        let Some(f) = d.faces.get_mut(k) else {
            continue;
        };
        let (kind, rules, name) = printed_fields(p, i);
        let kind = kind
            .or_else(|| translated_type_line(&f.type_line.en, lang))
            .unwrap_or_else(|| f.type_line.en.clone());
        *f.type_line.get_mut(lang) = kind;
        if p.is_some() {
            // Una carta sin texto (una tierra básica) tampoco lo tiene en
            // otro idioma.
            *f.rules.get_mut(lang) = rules.unwrap_or_else(|| f.rules.en.clone());
        } else {
            f.rules.others.remove(&lang);
        }
        f.set_printed_name(lang, name);
    }
    if en.layout == "modal_dfc" {
        strip_mdfc_tab_in(&mut d.faces, lang);
    }
    let without = match p {
        None => true,
        Some(e) => !has_printed_text(e) && !en.oracle_text.as_deref().unwrap_or("").is_empty(),
    };
    d.set_textless(lang, without);
}

/// La instantánea completa de una carta para diseñar en `lang`: el inglés,
/// el español, la carta fundida de un meld y, si es otro, ese idioma.
pub async fn full_data<A: CardApi>(
    db: &Db,
    api: &A,
    en: &ScryCard,
    lang: DesignLang,
) -> AppResult<CardData> {
    let es = spanish_printing(db, api, en).await?;
    let melded = melded(db, api, en).await?;
    let mut d = with_melded(data_of(en, es.as_ref(), crate::store::now_ms()), melded);
    if !matches!(lang, DesignLang::Es | DesignLang::En) {
        let p = printing(db, api, en, lang).await?;
        add_language(&mut d, en, lang, p.as_ref());
    }
    Ok(d)
}

/// Los textos de `lang` (ni español ni inglés) de un diseño que aún no los
/// tiene: el nombre temático, si se puso uno en inglés o en español (si no,
/// el impreso en ese idioma o el inglés), y el sabor.
pub fn fill_texts(d: &mut CardDesign, lang: DesignLang) {
    if matches!(lang, DesignLang::Es | DesignLang::En) {
        return;
    }
    for (i, f) in d.faces.iter_mut().enumerate() {
        if f.texts.has(lang) {
            continue;
        }
        let data = d.card.faces.get(i);
        let official_en = data.map_or("", |x| x.name.as_str());
        let official_es = data
            .and_then(|x| x.printed_name_es.as_deref())
            .unwrap_or(official_en);
        let themed = [
            (f.texts.en.name.trim(), official_en),
            (f.texts.es.name.trim(), official_es),
        ]
        .into_iter()
        .find(|(n, o)| !n.is_empty() && n != o)
        .map(|(n, _)| n.to_string());
        let name = themed
            .or_else(|| data.and_then(|x| x.printed_name(lang)).map(str::to_string))
            .unwrap_or_else(|| official_en.to_string());
        let flavor = if f.texts.en.flavor.trim().is_empty() {
            f.texts.es.flavor.clone()
        } else {
            f.texts.en.flavor.clone()
        };
        f.texts.others.insert(
            lang,
            FaceTexts {
                name,
                flavor,
                ..FaceTexts::default()
            },
        );
    }
}

/// Meld: la carta fundida de esta parte (de Scryfall, con su española si la
/// hay) y si su mitad de arriba va en el dorso de esta.
pub async fn melded<A: CardApi>(
    db: &Db,
    api: &A,
    en: &ScryCard,
) -> AppResult<Option<(ScryCard, Option<ScryCard>, bool)>> {
    if en.layout != "meld" {
        return Ok(None);
    }
    let Some(part) = en.all_parts.iter().find(|p| p.component == "meld_result") else {
        return Ok(None);
    };
    if part.id == en.id {
        return Ok(None);
    }
    let res = full_card(db, api, &part.id).await?;
    let res_es = spanish_printing(db, api, &res).await?;
    // La parte que comparte número con la fundida (15a ↔ 15b) lleva la
    // mitad de arriba.
    let num = |s: &str| {
        s.trim_end_matches(|c: char| c.is_ascii_alphabetic())
            .to_string()
    };
    let top = num(&res.collector_number) == num(&en.collector_number);
    Ok(Some((res, res_es, top)))
}

/// Añade la carta fundida como segunda cara.
pub fn with_melded(mut d: CardData, f: Option<(ScryCard, Option<ScryCard>, bool)>) -> CardData {
    if let Some((res, res_es, top)) = f {
        d.faces.push(face_of(&res, res_es.as_ref(), None));
        d.meld_top = Some(top);
    }
    d
}

/// El estilo de partida: paisaje para las tierras básicas; si no, el de la
/// colección o el despejado.
fn initial_style(d: &CardData, collection_data: Option<&Collection>) -> DesignStyle {
    let basic = d
        .faces
        .first()
        .is_some_and(|f| f.type_line.en.starts_with("Basic Land"));
    if basic {
        DesignStyle::FullArt
    } else {
        collection_data.map_or(DesignStyle::Borderless, |c| c.default_style)
    }
}

/// Monta el borrador de una carta del deck.
pub fn assemble_draft(
    card: &DeckCard,
    data: CardData,
    collection_data: Option<&Collection>,
    used: &[String],
) -> DesignDraft {
    let mut notices = Vec::new();
    if data.textless_es {
        notices.push(DesignWarning::NoOfficialText);
    }
    let faces = data
        .faces
        .iter()
        .map(|f| FaceDesign {
            art: None,
            texts: ByLang {
                es: FaceTexts {
                    name: f.printed_name_es.clone().unwrap_or_else(|| f.name.clone()),
                    ..FaceTexts::default()
                },
                en: FaceTexts {
                    name: f.name.clone(),
                    ..FaceTexts::default()
                },
                others: Default::default(),
            },
            settings: None,
        })
        .collect();
    let number = next_number(used.iter().map(String::as_str), data.is_token());
    let design = CardDesign {
        version: DESIGN_VERSION,
        status: DesignStatus::Draft,
        collection: collection_data.map(|c| c.id.clone()),
        style: initial_style(&data, collection_data),
        // El estilo propio del pack de la colección (no en las básicas, que
        // van en paisaje).
        pack_style: (initial_style(&data, collection_data) != DesignStyle::FullArt)
            .then(|| collection_data.and_then(|c| c.default_pack_style.clone()))
            .flatten(),
        pack_variant: None,
        frame: None,
        faces,
        before: BeforeDesign {
            source: card.source.clone(),
            front: card.front.clone(),
            back: card.back.clone(),
            edits: card.edits,
        },
        card: data,
        footer: FooterOptions {
            number,
            ..FooterOptions::default()
        },
        options: DesignOptions {
            show_flavor: true,
            ..DesignOptions::default()
        },
        emblem: EmblemChoice::Inherit,
        thumb_key: None,
    };
    DesignDraft {
        design,
        warnings: notices,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scryfall::resolve::tests::sample_card;

    fn dusk_es() -> ScryCard {
        serde_json::from_str(include_str!("../scryfall/fixtures/dusk-dawn-es.json")).unwrap()
    }

    #[test]
    fn cockatrice_token_gives_design_data() {
        let f = crate::sources::cockatrice::CockatriceToken {
            id: "ba15".into(),
            name: "Kelp".into(),
            kind: "Creature — Plant Wall".into(),
            text: "Defender".into(),
            pt: Some("0/1".into()),
            colors: "U".into(),
            images: vec![("ME2".into(), "https://x/kelp.jpg".into())],
            creators: vec!["Wall of Kelp".into()],
        };
        let d = cockatrice_data(&f, DesignLang::Fr, 1);
        assert!(d.scryfall_id.is_empty());
        assert_eq!(d.key(), "cockatrice:ba15");
        assert!(d.is_token());
        assert_eq!(
            (d.colors.clone(), d.set.as_str()),
            (vec!["U".to_string()], "me2")
        );
        let face = &d.faces[0];
        assert_eq!(face.type_line.en, "Token Creature — Plant Wall");
        assert_eq!(face.rules.en, "Defender");
        assert_eq!(
            (face.power.as_deref(), face.toughness.as_deref()),
            (Some("0"), Some("1"))
        );
        // Sin impresiones en otros idiomas: avisa y se escriben a mano.
        assert!(d.textless_es && d.is_textless_in(DesignLang::Fr));
        assert!(d.has_language(DesignLang::Fr));
    }

    #[test]
    fn spanish_dusk_dawn_gives_two_aftermath_faces() {
        let es = dusk_es();
        // La impresión española trae también el Oracle en inglés.
        let d = data_of(&es, Some(&es), 1);
        assert_eq!(d.faces.len(), 2);
        assert!(!d.textless_es);
        let dawn = &d.faces[1];
        assert_eq!(dawn.name, "Dawn");
        assert_eq!(dawn.printed_name_es.as_deref(), Some("Alba"));
        assert!(dawn.rules.es.starts_with("Secuela."));
        assert!(dawn.rules.en.starts_with("Aftermath"));
        assert_eq!(dawn.mana_cost, "{3}{W}{W}");
        assert_eq!(dawn.type_line.es, "Conjuro");
    }

    #[test]
    fn missing_spanish_printing_warns() {
        let en = sample_card(serde_json::json!({
            "id":"p","name":"Progenitus","lang":"en","set":"con","collector_number":"121",
            "layout":"normal","mana_cost":"{W}{W}{U}{U}{B}{B}{R}{R}{G}{G}",
            "type_line":"Legendary Creature — Hydra Avatar","oracle_text":"Protection from everything.",
            "power":"10","toughness":"10","rarity":"mythic","full_art":false
        }));
        let d = data_of(&en, None, 1);
        assert!(d.textless_es);
        assert_eq!(d.faces[0].rules.es, "Protection from everything.");
        assert_eq!(d.faces[0].power.as_deref(), Some("10"));
        let card = DeckCard {
            id: "c".into(),
            source: CardSource::Scryfall {
                scryfall_id: "p".into(),
            },
            front: None,
            back: proxy_core::model::BackSpec::DeckDefault,
            edits: Default::default(),
            locked: false,
            meta: Default::default(),
            design: None,
            mark: None,
        };
        let b = assemble_draft(&card, d, None, &["0001".into(), "T001".into()]);
        assert_eq!(b.warnings, vec![DesignWarning::NoOfficialText]);
        assert_eq!(b.design.footer.number, "0002");
        assert_eq!(b.design.style, DesignStyle::Borderless);
        assert_eq!(b.design.faces[0].texts.en.name, "Progenitus");
    }

    /// Solo sabe contestar a la búsqueda de una carta española por su tipo.
    struct TypesApi(Vec<ScryCard>);

    impl CardApi for TypesApi {
        async fn collection(
            &self,
            _: &[crate::scryfall::models::Identifier],
        ) -> AppResult<crate::scryfall::models::Collection> {
            Err(AppError::new(ErrorCode::Network))
        }
        async fn card(&self, _: &str) -> AppResult<Option<ScryCard>> {
            Ok(None)
        }
        async fn card_lang(&self, _: &str, _: &str, _: &str) -> AppResult<Option<ScryCard>> {
            Ok(None)
        }
        async fn search(&self, _: &str, _: bool, _: usize) -> AppResult<Vec<ScryCard>> {
            Ok(self.0.clone())
        }
        async fn download(&self, _: &str) -> AppResult<Vec<u8>> {
            Err(AppError::new(ErrorCode::Network))
        }
    }

    #[tokio::test]
    async fn printing_without_type_line_borrows_it_from_same_type() {
        let en = sample_card(serde_json::json!({
            "id":"e","name":"Rogue's Passage","lang":"en","set":"hoc","collector_number":"212",
            "layout":"normal","type_line":"Land","oracle_text":"{T}: Add {C}."
        }));
        // Como la de FIC: tiene el texto impreso pero no el tipo.
        let mut es = en.clone();
        es.lang = "es".into();
        es.printed_text = Some("{T}: Agrega {C}.".into());
        let another = sample_card(serde_json::json!({
            "id":"o","name":"Command Tower","lang":"es","set":"x","collector_number":"1",
            "layout":"normal","type_line":"Land","printed_type_line":"Tierra"
        }));
        complete_type_line(&TypesApi(vec![another]), &en, &mut es, "es").await;
        assert_eq!(es.printed_type_line.as_deref(), Some("Tierra"));
        let d = data_of(&en, Some(&es), 1);
        assert_eq!(d.faces[0].type_line.es, "Tierra");
        assert_eq!(d.faces[0].type_line.en, "Land");

        // Sin ninguna con ese tipo (o sin red) se queda como estaba.
        let mut lone = es.clone();
        lone.printed_type_line = None;
        complete_type_line(&TypesApi(Vec::new()), &en, &mut lone, "es").await;
        assert_eq!(lone.printed_type_line, None);
    }

    /// Apunta cada búsqueda y contesta con lo que tenga.
    struct RecordingApi(std::sync::Mutex<Vec<String>>, Vec<ScryCard>);

    impl CardApi for RecordingApi {
        async fn collection(
            &self,
            _: &[crate::scryfall::models::Identifier],
        ) -> AppResult<crate::scryfall::models::Collection> {
            Err(AppError::new(ErrorCode::Network))
        }
        async fn card(&self, _: &str) -> AppResult<Option<ScryCard>> {
            Ok(None)
        }
        async fn card_lang(&self, _: &str, _: &str, l: &str) -> AppResult<Option<ScryCard>> {
            if let Ok(mut v) = self.0.lock() {
                v.push(format!("card_lang {l}"));
            }
            Ok(None)
        }
        async fn search(&self, q: &str, _: bool, _: usize) -> AppResult<Vec<ScryCard>> {
            if let Ok(mut v) = self.0.lock() {
                v.push(q.to_string());
            }
            Ok(self.1.clone())
        }
        async fn download(&self, _: &str) -> AppResult<Vec<u8>> {
            Err(AppError::new(ErrorCode::Network))
        }
    }

    fn progenitus() -> ScryCard {
        sample_card(serde_json::json!({
            "id":"p","oracle_id":"o1","name":"Progenitus","lang":"en","set":"con","collector_number":"121",
            "layout":"normal","type_line":"Legendary Creature — Hydra Avatar",
            "oracle_text":"Protection from everything.","rarity":"mythic"
        }))
    }

    #[tokio::test]
    async fn french_searches_french_printing_and_romanian_nothing() {
        let db = Db::in_memory().unwrap();
        let mut fr = progenitus();
        fr.lang = "fr".into();
        fr.printed_name = Some("Progénitus".into());
        fr.printed_type_line = Some("Créature légendaire — hydre et avatar".into());
        fr.printed_text = Some("Protection contre tout.".into());
        let api = RecordingApi(Default::default(), vec![fr]);
        let en = progenitus();
        let p = printing(&db, &api, &en, DesignLang::Fr).await.unwrap();
        assert_eq!(api.0.lock().unwrap()[0], "oracleid:o1 lang:fr");
        let mut d = data_of(&en, None, 1);
        add_language(&mut d, &en, DesignLang::Fr, p.as_ref());
        let f = &d.faces[0];
        assert_eq!(f.printed_name(DesignLang::Fr), Some("Progénitus"));
        assert_eq!(f.rules.get(DesignLang::Fr), "Protection contre tout.");
        assert_eq!(
            f.type_line.get(DesignLang::Fr),
            "Créature légendaire — hydre et avatar"
        );
        assert!(!d.is_textless_in(DesignLang::Fr) && d.has_language(DesignLang::Fr));

        // En rumano no hay cartas: ninguna búsqueda, reglas en inglés y el
        // tipo, si se sabe, de las tablas.
        let api = RecordingApi(Default::default(), Vec::new());
        assert!(printing(&db, &api, &en, DesignLang::Ro)
            .await
            .unwrap()
            .is_none());
        assert!(api.0.lock().unwrap().is_empty());
        add_language(&mut d, &en, DesignLang::Ro, None);
        assert!(d.is_textless_in(DesignLang::Ro) && d.has_language(DesignLang::Ro));
        assert_eq!(
            d.faces[0].rules.get(DesignLang::Ro),
            "Protection from everything."
        );
        // «Legendary Creature — Hydra Avatar»: el tipo sale de la tabla y los
        // subtipos de criatura, que no se saben sin red, se quedan en inglés.
        assert_eq!(
            d.faces[0].type_line.get(DesignLang::Ro),
            "Creatură legendară — Hydra Avatar"
        );
        let mut land = sample_card(serde_json::json!({
            "id":"t","name":"Plains","lang":"en","set":"x","collector_number":"1",
            "layout":"normal","type_line":"Basic Land — Plains"
        }));
        land.oracle_id = None;
        let mut d = data_of(&land, None, 1);
        add_language(&mut d, &land, DesignLang::Pl, None);
        assert_eq!(
            d.faces[0].type_line.get(DesignLang::Pl),
            "Podstawowa kraina — Równina"
        );
    }

    #[test]
    fn basic_land_goes_full_art() {
        let en = sample_card(serde_json::json!({
            "id":"f","name":"Plains","lang":"en","set":"x","collector_number":"1",
            "layout":"normal","type_line":"Basic Land — Plains","rarity":"common","full_art":true
        }));
        let d = data_of(&en, Some(&en), 1);
        assert_eq!(initial_style(&d, None), DesignStyle::FullArt);
    }
}

/// Prueba en vivo (red): `cargo test --lib borrador::en_vivo -- --ignored --nocapture`.
#[cfg(test)]
mod live_tests {
    use super::*;
    use crate::scryfall::client::Scryfall;

    /// *Llanowar Elves* en alemán: nombre y tipo oficiales.
    #[tokio::test]
    #[ignore]
    async fn llanowar_elves_in_german() {
        let db = Db::in_memory().unwrap();
        let api = Scryfall::new().unwrap();
        let r = api
            .search("!\"Llanowar Elves\" set:m19", false, 1)
            .await
            .unwrap();
        let en = full_card(&db, &api, &r[0].id).await.unwrap();
        let d = full_data(&db, &api, &en, DesignLang::De).await.unwrap();
        println!("{:#?}", d.faces[0]);
        // El nombre alemán vigente (la impresión más reciente).
        assert_eq!(
            d.faces[0].printed_name(DesignLang::De),
            Some("Llanowarelfen")
        );
        assert_eq!(
            d.faces[0].type_line.get(DesignLang::De),
            "Kreatur — Elf, Druide"
        );
    }

    /// Las cartas de prueba de los dorados de layouts (Fase 5): baja sus
    /// datos de Scryfall y los deja en `proxy-core/tests/dorados/layouts/datos`.
    /// `cargo test --lib borrador::en_vivo::datos_de_layouts -- --ignored`.
    #[tokio::test]
    #[ignore]
    async fn data_for_layouts() {
        let db = Db::in_memory().unwrap();
        let api = Scryfall::new().unwrap();
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("crates/proxy-core/tests/dorados/layouts/datos");
        std::fs::create_dir_all(&dir).unwrap();
        let cards = [
            ("pw-3", "!\"Liliana of the Veil\""),
            ("pw-4", "!\"Jace, the Mind Sculptor\""),
            ("saga-urza", "!\"Urza's Saga\""),
            ("saga", "!\"The Eldest Reborn\""),
            ("clase", "!\"Artificer Class\""),
            ("caso", "!\"Case of the Locked Hothouse\""),
            ("partida", "!\"Fire // Ice\""),
            ("fusionar", "!\"Turn // Burn\""),
            ("secuela", "!\"Dusk // Dawn\""),
            ("habitacion", "!\"Bottomless Pool // Locker Room\""),
            ("aventura", "!\"Bonecrusher Giant\""),
            ("presagio", "!\"Bloomvine Regent\""),
            ("flip", "!\"Akki Lavarunner\""),
            ("transform", "!\"Delver of Secrets\""),
            ("mdfc", "!\"Valakut Awakening\""),
            ("batalla", "!\"Invasion of Zendikar\""),
            ("meld", "!\"Bruna, the Fading Light\""),
            ("reversible", "!\"Ajani Goldmane\" layout:reversible_card"),
            (
                "ficha2",
                "layout:double_faced_token t:angel t:demon include:extras",
            ),
            ("leveler", "!\"Student of Warfare\""),
            ("prototipo", "!\"Phyrexian Fleshgorger\""),
            ("mutar", "!\"Gemrazer\""),
            ("estacion", "!\"Atmospheric Greenhouse\""),
            (
                "emblema",
                "!\"Ajani, Adversary of Tyrants Emblem\" include:extras",
            ),
            ("mazmorra", "!\"Dungeon of the Mad Mage\""),
            ("plano", "!\"Akoum\" is:oversized"),
            ("plan", "!\"All in Good Time\" include:extras"),
            ("vanguard", "!\"Ashnod\" layout:vanguard"),
        ];
        for (file_stem, q) in cards {
            let r = api.search(q, false, 1).await.unwrap();
            let Some(c) = r.first() else {
                println!("{file_stem}: no está");
                continue;
            };
            let en = full_card(&db, &api, &c.id).await.unwrap();
            let es = spanish_printing(&db, &api, &en).await.unwrap();
            let f = melded(&db, &api, &en).await.unwrap();
            let d = with_melded(data_of(&en, es.as_ref(), 0), f);
            let json = serde_json::to_string_pretty(&d).unwrap();
            std::fs::write(dir.join(format!("{file_stem}.json")), json).unwrap();
            println!("{file_stem}: {} ({} caras)", d.layout, d.faces.len());
        }
    }

    #[tokio::test]
    #[ignore]
    async fn progenitus_and_arcades_in_spanish() {
        let db = Db::in_memory().unwrap();
        let api = Scryfall::new().unwrap();
        // Progenitus (Conflux, en inglés): busca la impresión española.
        let search_results = api
            .search("!\"Progenitus\" set:con", false, 1)
            .await
            .unwrap();
        let t = std::time::Instant::now();
        let en = full_card(&db, &api, &search_results[0].id).await.unwrap();
        println!("carta: {:?}", t.elapsed());
        let t = std::time::Instant::now();
        let es = spanish_printing(&db, &api, &en).await.unwrap();
        println!("española: {:?}", t.elapsed());
        let d = data_of(&en, es.as_ref(), 0);
        println!("{:#?}", d.faces[0]);
        assert!(!d.textless_es);
        assert!(d.faces[0].rules.es.contains("Progenitus"));
        assert!(d.faces[0].type_line.es.starts_with("Criatura legendaria"));
        // La caché vieja (sin `full_art`) se vuelve a pedir.
        assert!(cache::read(&db, &en.id)
            .unwrap()
            .unwrap()
            .0
            .complete_for_design());
    }
}
