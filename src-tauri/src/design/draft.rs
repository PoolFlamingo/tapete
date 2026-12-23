//! **Draft of a design** from the Scryfall card.
//!
//! English comes from the Oracle text (Scryfall brings it in any printing) and every other language
//! from the printing in that language: the same one if the deck card already is in it; otherwise,
//! the most recent; otherwise, the one with the same set and number. Without any, the Oracle text
//! with the `noOfficialText` notice. Spanish is always downloaded (as before there were more
//! languages); the others, only the design language of the deck (`add_language`). Romanian, Polish,
//! Dutch and Ukrainian have no cards: nothing is searched for and the type line comes from the
//! tables.

use tapete_core::design::draft::{next_number, translated_type_line};
use tapete_core::design::model::*;
use tapete_core::design::structure::clean;
use tapete_core::model::{CardSource, CardSourceKind, DeckCard, ExternalRef};

use crate::error::{AppError, AppResult, ErrorCode};
use crate::scryfall::cache;
use crate::scryfall::client::CardApi;
use crate::scryfall::models::{CardFace, ScryCard};
use crate::store::db::Db;

use super::translation::translate_type_line;

/// Layouts whose faces are designed separately (those of `card_faces`).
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

/// The Scryfall card linked to one of the deck.
pub fn linked_scryfall_id(c: &DeckCard) -> Option<&str> {
    match &c.source {
        CardSource::Scryfall { scryfall_id } | CardSource::Token { scryfall_id } => {
            Some(scryfall_id)
        }
        CardSource::Custom { scryfall_id, .. } => scryfall_id.as_deref(),
        CardSource::Blank => None,
    }
}

/// The card from another source linked to a custom card of the deck that has no Scryfall one (a
/// Cockatrice token).
pub fn external_ref(c: &DeckCard) -> Option<&ExternalRef> {
    match &c.source {
        CardSource::Custom {
            scryfall_id: None,
            external,
        } => external.as_ref(),
        _ => None,
    }
}

/// The snapshot of a Cockatrice token (Scryfall does not have it): its name, type, text and P/T in
/// English, with Spanish and the other languages marked as having no official text (it warns and
/// they are written by hand).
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
    // Without text, it does not lack Spanish either.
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

/// The card with the editor fields: from the cache if it has them; otherwise, it is requested again
/// and saved.
pub async fn full_card<A: CardApi>(db: &Db, api: &A, id: &str) -> AppResult<ScryCard> {
    if let Some((c, _)) = cache::read(db, id)? {
        if c.complete_for_design() {
            return Ok(c);
        }
    }
    let c = api
        .card(id)
        .await?
        .ok_or_else(|| AppError::new(ErrorCode::NotFound).with("card", id))?;
    cache::save(db, &c)?;
    Ok(c)
}

/// The Spanish printing of a card (`printing` in Spanish).
pub async fn spanish_printing<A: CardApi>(
    db: &Db,
    api: &A,
    c: &ScryCard,
) -> AppResult<Option<ScryCard>> {
    printing(db, api, c, DesignLang::Es).await
}

/// The printing of a card in `lang`, if it exists: that of the card itself if it is already in that
/// language; otherwise, **the most recent** (the current text, which in reprints fixes old
/// templates); otherwise, the one with the same set and number. If that printing does not bring the
/// type line (Scryfall leaves it blank in some), that of another card of the language with the same
/// type in English is taken, so that "Land" does not show up on a card in Spanish. In English and
/// in the languages without printed cards there is nothing to search for.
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

/// Fills in `es` (the printing in language `language_code`) the type lines it lacks. Without
/// network or without another card with that type, it stays as it was (then the offline tables are
/// tried; failing that, English).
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
        if !all.is_empty() {
            let mut e = all.remove(0);
            borrow_printed_names(&mut e, &all);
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

/// Scryfall gives some printings the English name with the rules translated (Growing Rites of
/// Itlimoc in Spanish, LCI): the name is taken from another printing in the same language
/// (`others`, the most recent first), because the rules use the translated one.
fn borrow_printed_names(p: &mut ScryCard, others: &[ScryCard]) {
    fn translated<'a>(printed: Option<&'a String>, name: &str) -> Option<&'a String> {
        printed.filter(|n| *n != name && !n.contains(" // "))
    }
    if p.card_faces.is_empty() {
        if translated(p.printed_name.as_ref(), &p.name).is_none() {
            if let Some(n) = others
                .iter()
                .find_map(|o| translated(o.printed_name.as_ref(), &p.name))
            {
                p.printed_name = Some(n.clone());
            }
        }
        return;
    }
    for (i, f) in p.card_faces.iter_mut().enumerate() {
        if translated(f.printed_name.as_ref(), &f.name).is_some() {
            continue;
        }
        if let Some(n) = others.iter().find_map(|o| {
            let other = o.card_faces.get(i).filter(|x| x.name == f.name)?;
            translated(other.printed_name.as_ref(), &f.name)
        }) {
            f.printed_name = Some(n.clone());
        }
    }
}

fn has_printed_text(c: &ScryCard) -> bool {
    c.printed_text.is_some()
        || c.card_faces.iter().any(|f| f.printed_text.is_some())
        || c.printed_type_line.is_some()
}

/// Type line, rules and printed name of a face (or of the card, with `i = None`) in a printing.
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
                // Some printing brings the name of the whole card on each face ("Dusk // Dawn"):
                // that one is no good for the face.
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
        // The faces bring their cost (the back one of a transforming card, empty); single-faced
        // cards, the one above.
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
            // A card without text (a basic land) does not have it in Spanish either.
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

/// The mechanical snapshot.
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

/// The MDFC printings bring at the end of each face the tab of the other one ("Tierra / {T}: Agrega
/// {R}."); the engine already paints it.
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

/// Adds to the snapshot the texts of `lang` (neither Spanish nor English, which `data_of` handles)
/// from printing `p` in that language. Without a printing, the language is marked as textless (it
/// falls back to the Oracle text) and the type line comes from the offline tables, if known. The
/// melded card of a meld (the second face) keeps English.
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
            // A card without text (a basic land) does not have it in another language either.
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

/// The complete snapshot of a card for designing in `lang`: English, Spanish, the melded card of a
/// meld and, if it is another one, that language.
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

/// The texts of `lang` (neither Spanish nor English) of a design that does not have them yet: the
/// thematic name, if one was set in English or in Spanish (otherwise, the printed one in that
/// language or the English one), and the flavor text.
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

/// Meld: the melded card of this part (from Scryfall, with its Spanish one if there is one) and
/// whether its top half goes on the back of this one.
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
    // The part that shares its number with the melded card (15a ↔ 15b) carries the top half.
    let num = |s: &str| {
        s.trim_end_matches(|c: char| c.is_ascii_alphabetic())
            .to_string()
    };
    let top = num(&res.collector_number) == num(&en.collector_number);
    Ok(Some((res, res_es, top)))
}

/// Adds the melded card as a second face.
pub fn with_melded(mut d: CardData, f: Option<(ScryCard, Option<ScryCard>, bool)>) -> CardData {
    if let Some((res, res_es, top)) = f {
        d.faces.push(face_of(&res, res_es.as_ref(), None));
        d.meld_top = Some(top);
    }
    d
}

/// The starting style: full art for basic lands; otherwise, that of the collection or the
/// borderless one.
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

/// Assembles the draft of a deck card.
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
        // The pack's own style of the collection (not on basics, which use full art).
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
        // Without printings in other languages: it warns and they are written by hand.
        assert!(d.textless_es && d.is_textless_in(DesignLang::Fr));
        assert!(d.has_language(DesignLang::Fr));
    }

    #[test]
    fn spanish_dusk_dawn_gives_two_aftermath_faces() {
        let es = dusk_es();
        // The Spanish printing also brings the Oracle text in English.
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
            back: tapete_core::model::BackSpec::DeckDefault,
            edits: Default::default(),
            locked: false,
            meta: Default::default(),
            design: None,
            mark: None,
            own_data: None,
        };
        let b = assemble_draft(&card, d, None, &["0001".into(), "T001".into()]);
        assert_eq!(b.warnings, vec![DesignWarning::NoOfficialText]);
        assert_eq!(b.design.footer.number, "0002");
        assert_eq!(b.design.style, DesignStyle::Borderless);
        assert_eq!(b.design.faces[0].texts.en.name, "Progenitus");
    }

    /// It only knows how to answer the search for a Spanish card by its type.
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
        // Like the FIC one: it has the printed text but not the type.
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

        // Without any with that type (or without network) it stays as it was.
        let mut lone = es.clone();
        lone.printed_type_line = None;
        complete_type_line(&TypesApi(Vec::new()), &en, &mut lone, "es").await;
        assert_eq!(lone.printed_type_line, None);
    }

    /// Records every search and answers with what it has.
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
    async fn name_left_in_english_comes_from_another_printing() {
        let db = Db::in_memory().unwrap();
        let card = |id: &str, set: &str, released: &str, names: [&str; 2]| {
            sample_card(serde_json::json!({
                "id":id,"oracle_id":"o2","name":"Treasure Map // Treasure Cove","lang":"es",
                "set":set,"collector_number":"1","layout":"transform","released_at":released,
                "card_faces":[
                    {"name":"Treasure Map","printed_name":names[0],"printed_text":"Pon un contador sobre el Mapa del tesoro."},
                    {"name":"Treasure Cove","printed_name":names[1],"printed_text":"(Se transforma del Mapa del tesoro.)"}
                ]
            }))
        };
        let old = card(
            "x",
            "xln",
            "2017-09-29",
            ["Mapa del tesoro", "Cala del tesoro"],
        );
        let new = card("l", "lci", "2023-11-17", ["Treasure Map", "Treasure Cove"]);
        let mut en = new.clone();
        en.id = "e".into();
        en.lang = "en".into();
        let api = RecordingApi(Default::default(), vec![old, new.clone()]);
        let p = printing(&db, &api, &en, DesignLang::Es)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(p.id, "l");
        assert_eq!(
            p.card_faces[0].printed_name.as_deref(),
            Some("Mapa del tesoro")
        );
        assert_eq!(
            p.card_faces[1].printed_name.as_deref(),
            Some("Cala del tesoro")
        );
        // Without another printing, it stays as it was.
        let api = RecordingApi(Default::default(), vec![new]);
        let p = printing(&db, &api, &en, DesignLang::Es)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            p.card_faces[0].printed_name.as_deref(),
            Some("Treasure Map")
        );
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

        // There are no cards in Romanian: no searches, rules in English and the type, if known,
        // from the tables.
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
        // "Legendary Creature — Hydra Avatar": the type comes from the table and the creature
        // subtypes, which cannot be known offline, stay in English.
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

/// Live test (network): `cargo test --lib draft::live_tests -- --ignored --nocapture`.
#[cfg(test)]
mod live_tests {
    use super::*;
    use crate::scryfall::client::Scryfall;

    /// *Llanowar Elves* in German: official name and type.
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
        // The current German name (the most recent printing).
        assert_eq!(
            d.faces[0].printed_name(DesignLang::De),
            Some("Llanowarelfen")
        );
        assert_eq!(
            d.faces[0].type_line.get(DesignLang::De),
            "Kreatur — Elf, Druide"
        );
    }

    /// The test cards of the layout golden tests (Phase 5): downloads their data from Scryfall and
    /// leaves it in `tapete-core/tests/goldens/layouts/data`. `cargo test --lib
    /// draft::live_tests::data_for_layouts -- --ignored`.
    #[tokio::test]
    #[ignore]
    async fn data_for_layouts() {
        let db = Db::in_memory().unwrap();
        let api = Scryfall::new().unwrap();
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("crates/tapete-core/tests/goldens/layouts/data");
        std::fs::create_dir_all(&dir).unwrap();
        let cards = [
            ("pw-3", "!\"Liliana of the Veil\""),
            ("pw-4", "!\"Jace, the Mind Sculptor\""),
            ("saga-urza", "!\"Urza's Saga\""),
            ("saga", "!\"The Eldest Reborn\""),
            ("class", "!\"Artificer Class\""),
            ("case", "!\"Case of the Locked Hothouse\""),
            ("split", "!\"Fire // Ice\""),
            ("fuse", "!\"Turn // Burn\""),
            ("aftermath", "!\"Dusk // Dawn\""),
            ("room", "!\"Bottomless Pool // Locker Room\""),
            ("adventure", "!\"Bonecrusher Giant\""),
            ("omen", "!\"Bloomvine Regent\""),
            ("flip", "!\"Akki Lavarunner\""),
            ("transform", "!\"Delver of Secrets\""),
            ("mdfc", "!\"Valakut Awakening\""),
            ("battle", "!\"Invasion of Zendikar\""),
            ("meld", "!\"Bruna, the Fading Light\""),
            ("reversible", "!\"Ajani Goldmane\" layout:reversible_card"),
            (
                "token2",
                "layout:double_faced_token t:angel t:demon include:extras",
            ),
            ("leveler", "!\"Student of Warfare\""),
            ("prototype", "!\"Phyrexian Fleshgorger\""),
            ("mutate", "!\"Gemrazer\""),
            ("station", "!\"Atmospheric Greenhouse\""),
            (
                "emblem",
                "!\"Ajani, Adversary of Tyrants Emblem\" include:extras",
            ),
            ("dungeon", "!\"Dungeon of the Mad Mage\""),
            ("plane", "!\"Akoum\" is:oversized"),
            ("scheme", "!\"All in Good Time\" include:extras"),
            ("vanguard", "!\"Ashnod\" layout:vanguard"),
        ];
        for (file_stem, q) in cards {
            let r = api.search(q, false, 1).await.unwrap();
            let Some(c) = r.first() else {
                println!("{file_stem}: not found");
                continue;
            };
            let en = full_card(&db, &api, &c.id).await.unwrap();
            let es = spanish_printing(&db, &api, &en).await.unwrap();
            let f = melded(&db, &api, &en).await.unwrap();
            let d = with_melded(data_of(&en, es.as_ref(), 0), f);
            let json = serde_json::to_string_pretty(&d).unwrap();
            std::fs::write(dir.join(format!("{file_stem}.json")), json).unwrap();
            println!("{file_stem}: {} ({} faces)", d.layout, d.faces.len());
        }
    }

    #[tokio::test]
    #[ignore]
    async fn progenitus_and_arcades_in_spanish() {
        let db = Db::in_memory().unwrap();
        let api = Scryfall::new().unwrap();
        // Progenitus (Conflux, in English): looks for the Spanish printing.
        let search_results = api
            .search("!\"Progenitus\" set:con", false, 1)
            .await
            .unwrap();
        let t = std::time::Instant::now();
        let en = full_card(&db, &api, &search_results[0].id).await.unwrap();
        println!("card: {:?}", t.elapsed());
        let t = std::time::Instant::now();
        let es = spanish_printing(&db, &api, &en).await.unwrap();
        println!("Spanish: {:?}", t.elapsed());
        let d = data_of(&en, es.as_ref(), 0);
        println!("{:#?}", d.faces[0]);
        assert!(!d.textless_es);
        assert!(d.faces[0].rules.es.contains("Progenitus"));
        assert!(d.faces[0].type_line.es.starts_with("Criatura legendaria"));
        // The old cache (without `full_art`) is requested again.
        assert!(cache::read(&db, &en.id)
            .unwrap()
            .unwrap()
            .0
            .complete_for_design());
    }
}
