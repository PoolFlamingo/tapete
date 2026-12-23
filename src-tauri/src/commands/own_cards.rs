//! **Experimental cards**: writing by hand which card an unlinked one is, making new ones from
//! nothing, reading them from a text or a photo and finding out whether they are already out. The
//! work is in `design::own_cards` and in `tapete_core::design::own_card`.
//!
//! As in the editor, nothing here writes the deck: the cards are returned and the screen puts them
//! in it (undo keeps working).

use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use tapete_core::design::draft::{next_number, number};
use tapete_core::design::language_types::english_type_line;
use tapete_core::design::model::DesignLang;
use tapete_core::design::own_card::{self, OwnSheet, ReadLine};
use tapete_core::model::DeckCard;
use tauri::{AppHandle, Manager, State};
use ts_rs::TS;

use super::cards::{summarize, CardSummary};
use crate::design::draft;
use crate::design::own_cards::{self, OwnDraft, MAX_COPIES};
use crate::error::{AppError, AppResult, ErrorCode};
use crate::scryfall::cache;
use crate::scryfall::client::CardApi;
use crate::scryfall::models::{Identifier, ScryCard};
use crate::state::AppState;
use crate::store::collections;

/// With what the proxies are painted, as the screen says it.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OwnPaint {
    /// The collection of new designs.
    #[ts(optional)]
    pub collection: Option<String>,
    /// The footer numbers already in the deck.
    pub used: Vec<String>,
    pub lang: DesignLang,
}

impl OwnPaint {
    fn draft(self, state: &AppState) -> AppResult<OwnDraft> {
        let collection = match &self.collection {
            Some(c) => collections::get(&state.db, c)?,
            None => None,
        };
        Ok(OwnDraft {
            collection,
            used: self.used,
            lang: self.lang,
        })
    }
}

async fn on_thread<T: Send + 'static>(
    app: AppHandle,
    f: impl FnOnce(&AppState) -> AppResult<T> + Send + 'static,
) -> AppResult<T> {
    tauri::async_runtime::spawn_blocking(move || f(&app.state::<AppState>()))
        .await
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))?
}

/// The same, for what paints proxies: with the mana symbols, which are downloaded the first time.
/// Without a connection they are painted anyway, as in the editor.
async fn painting<T: Send + 'static>(
    app: AppHandle,
    f: impl FnOnce(&AppState) -> AppResult<T> + Send + 'static,
) -> AppResult<T> {
    {
        let state = app.state::<AppState>();
        if let Err(e) = state.design.ensure_symbols(&state.scryfall, false).await {
            tracing::warn!(code = ?e.code, "own cards: painted without the mana symbols");
        }
    }
    on_thread(app, f).await
}

/// Distributes the pasted text of a card (a spoiler) over the sheet.
#[tauri::command]
pub fn own_card_parse(text: String) -> OwnSheet {
    own_card::parse(&text)
}

/// Reads the sheet from the card's image (OCR; the models are downloaded the first time). The mana
/// cost has to be written: its symbols are not read.
#[tauri::command]
pub async fn own_card_read_image(state: State<'_, AppState>, blob: String) -> AppResult<OwnSheet> {
    let (bytes, _) = state.read_blob(&blob)?;
    let img = tapete_core::imaging::decode::decode(&bytes)?;
    let read = super::identify::read_image(&state, img).await?;
    Ok(from_read(&read.lines))
}

fn from_read(lines: &[crate::ocr::OcrLine]) -> OwnSheet {
    let lines: Vec<ReadLine> = lines
        .iter()
        .map(|l| ReadLine {
            text: &l.text,
            x: l.x,
            y: l.y,
            height: l.height,
        })
        .collect();
    own_card::from_lines(&lines)
}

/// The sheet of a card to go on writing it: what was written or, the first time, its name.
#[tauri::command]
pub fn own_card_sheet(card: DeckCard) -> OwnSheet {
    match card.own() {
        Some(d) => own_card::sheet_of(d),
        None => own_card::only_name(&card.meta.name),
    }
}

/// What the app understands of a sheet while it is written.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OwnSummary {
    pub mana_value: f64,
    pub colors: Vec<String>,
    pub color_identity: Vec<String>,
    pub keywords: Vec<String>,
    pub faces: Vec<OwnFaceSummary>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OwnFaceSummary {
    /// The cost with its braces; `None` if something in it is not a mana symbol.
    pub cost: Option<String>,
    /// The type line in English; `None` if it is not understood (or there is none).
    pub type_line: Option<String>,
}

#[tauri::command]
pub fn own_card_summary(sheet: OwnSheet) -> OwnSummary {
    let d = own_card::build(&sheet, 0);
    OwnSummary {
        mana_value: d.cmc,
        colors: d.colors,
        color_identity: d.color_identity,
        keywords: d.keywords,
        faces: sheet
            .faces
            .iter()
            .take(sheet.layout.faces())
            .map(|f| OwnFaceSummary {
                cost: own_card::normalize_cost(&f.mana_cost),
                type_line: english_type_line(&f.type_line),
            })
            .collect(),
    }
}

/// New cards from nothing: `copies` of the one the sheet describes, with their proxy painted.
#[tauri::command]
pub async fn own_card_create(
    app: AppHandle,
    sheet: OwnSheet,
    copies: u32,
    paint: OwnPaint,
) -> AppResult<Vec<DeckCard>> {
    painting(app, move |s| {
        let how = paint.draft(s)?;
        own_cards::create(s, &sheet, copies, &how)
    })
    .await
}

/// A name of a list and how many copies of it.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OwnName {
    pub name: String,
    pub copies: u32,
}

/// The most different names taken from a list at once.
const MAX_NAMES: usize = 250;

/// What a list names and was not found, as cards of the deck: a proxy with only its name for each
/// copy, ready to be written.
#[tauri::command]
pub async fn own_cards_from_list(
    app: AppHandle,
    names: Vec<OwnName>,
    paint: OwnPaint,
) -> AppResult<Vec<DeckCard>> {
    painting(app, move |s| {
        let how = paint.draft(s)?;
        from_list(s, &names, &how)
    })
    .await
}

fn from_list(state: &AppState, names: &[OwnName], how: &OwnDraft) -> AppResult<Vec<DeckCard>> {
    let names: Vec<&OwnName> = names
        .iter()
        .filter(|n| !n.name.trim().is_empty() && n.copies > 0)
        .take(MAX_NAMES)
        .collect();
    // The numbers, in the order of the list, before painting them all at the same time.
    let first: u32 = next_number(how.used.iter().map(String::as_str), false)
        .parse()
        .unwrap_or(1);
    let made: Vec<Vec<DeckCard>> = names
        .par_iter()
        .enumerate()
        .map(|(i, n)| {
            let before = first + i as u32;
            let how = OwnDraft {
                used: vec![number(before.saturating_sub(1), false)],
                ..how.clone()
            };
            own_cards::create(
                state,
                &own_card::only_name(n.name.trim()),
                n.copies.min(MAX_COPIES),
                &how,
            )
        })
        .collect::<AppResult<_>>()?;
    Ok(made.into_iter().flatten().collect())
}

/// Says which card these ones are (the copies of one, linked to nothing).
#[tauri::command]
pub async fn own_card_write(
    app: AppHandle,
    cards: Vec<DeckCard>,
    sheet: OwnSheet,
    paint: OwnPaint,
) -> AppResult<Vec<DeckCard>> {
    painting(app, move |s| {
        let how = paint.draft(s)?;
        own_cards::write(s, &cards, &sheet, &how)
    })
    .await
}

/// A card written by hand that Scryfall already has.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReleasedCard {
    /// The name asked for.
    pub name: String,
    pub card: CardSummary,
}

/// Which of these names Scryfall already has (exactly that name: nothing is guessed).
#[tauri::command]
pub async fn own_cards_released(
    state: State<'_, AppState>,
    names: Vec<String>,
) -> AppResult<Vec<ReleasedCard>> {
    let found = released(&state, state.scryfall.as_ref(), &names).await?;
    let (names, cards): (Vec<String>, Vec<ScryCard>) = found.into_iter().unzip();
    Ok(names
        .into_iter()
        .zip(summarize(&state, cards))
        .map(|(name, card)| ReleasedCard { name, card })
        .collect())
}

/// Whether a Scryfall card is the one with this name, whole or that of its front face.
fn is_named(c: &ScryCard, name: &str) -> bool {
    let name = name.trim().to_lowercase();
    let whole = c.name.to_lowercase();
    whole == name || whole.split(" // ").next() == Some(name.as_str())
}

async fn released<A: CardApi>(
    state: &AppState,
    api: &A,
    names: &[String],
) -> AppResult<Vec<(String, ScryCard)>> {
    let mut asked: Vec<&String> = Vec::new();
    for n in names {
        if !n.trim().is_empty() && !asked.iter().any(|x| x.eq_ignore_ascii_case(n)) {
            asked.push(n);
        }
    }
    let mut out = Vec::new();
    for batch in asked.chunks(75) {
        let ids: Vec<Identifier> = batch
            .iter()
            .map(|n| Identifier::Name {
                // Of two faces, Scryfall is asked for the first one.
                name: n.split(" // ").next().unwrap_or(n).trim().to_string(),
            })
            .collect();
        let r = api.collection(&ids).await?;
        for n in batch {
            let front = n.split(" // ").next().unwrap_or(n);
            if let Some(c) = r.data.iter().find(|c| is_named(c, n) || is_named(c, front)) {
                cache::save(&state.db, c)?;
                out.push(((*n).clone(), c.clone()));
            }
        }
    }
    Ok(out)
}

/// Links the copies of a card written by hand to its Scryfall one, now that it is out, keeping their
/// image or their design (which gets the official data).
#[tauri::command]
pub async fn own_card_release(
    app: AppHandle,
    state: State<'_, AppState>,
    cards: Vec<DeckCard>,
    scryfall_id: String,
    lang: DesignLang,
) -> AppResult<Vec<DeckCard>> {
    let api = state.scryfall.clone();
    let en = draft::full_card(&state.db, api.as_ref(), &scryfall_id).await?;
    let data = draft::full_data(&state.db, api.as_ref(), &en, lang).await?;
    painting(app, move |s| {
        cards
            .iter()
            .map(|c| own_cards::release(s, c, &data, lang))
            .collect()
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scryfall::models::Collection;
    use crate::scryfall::resolve::tests::sample_card;
    use crate::state::Paths;

    fn state() -> (tempfile::TempDir, AppState) {
        let dir = tempfile::tempdir().unwrap();
        let s = AppState::open(Paths {
            data: dir.path().join("data"),
            cache: dir.path().join("cache"),
        })
        .unwrap();
        (dir, s)
    }

    /// A Scryfall with only these cards.
    struct Has(Vec<ScryCard>);

    impl CardApi for Has {
        async fn collection(&self, ids: &[Identifier]) -> AppResult<Collection> {
            let data = ids
                .iter()
                .filter_map(|i| match i {
                    Identifier::Name { name } => self.0.iter().find(|c| is_named(c, name)),
                    _ => None,
                })
                .cloned()
                .collect();
            Ok(Collection {
                data,
                not_found: Vec::new(),
            })
        }
        async fn card(&self, _: &str) -> AppResult<Option<ScryCard>> {
            Ok(None)
        }
        async fn card_lang(&self, _: &str, _: &str, _: &str) -> AppResult<Option<ScryCard>> {
            Ok(None)
        }
        async fn search(&self, _: &str, _: bool, _: usize) -> AppResult<Vec<ScryCard>> {
            Ok(Vec::new())
        }
        async fn download(&self, _: &str) -> AppResult<Vec<u8>> {
            Err(AppError::new(ErrorCode::Network))
        }
    }

    #[test]
    fn what_a_list_names_goes_in_as_proxies_with_their_number() {
        let (_dir, s) = state();
        let name = |n: &str, copies| OwnName {
            name: n.into(),
            copies,
        };
        let how = OwnDraft {
            used: vec!["0003".into()],
            ..OwnDraft::default()
        };
        let v = from_list(
            &s,
            &[
                name("Bala", 1),
                name(" ", 1),
                name("Reef", 2),
                name("No", 0),
            ],
            &how,
        )
        .unwrap();
        let seen: Vec<_> = v
            .iter()
            .map(|c| {
                let d = c.design.as_ref().unwrap();
                (c.meta.name.as_str(), d.footer.number.as_str())
            })
            .collect();
        assert_eq!(seen, [("Bala", "0004"), ("Reef", "0005"), ("Reef", "0005")]);
        assert!(v.iter().all(|c| c.own().is_some_and(own_card::is_blank)));
    }

    #[tokio::test]
    async fn only_the_exact_names_are_out() {
        let (_dir, s) = state();
        let card = |id: &str, name: &str| {
            sample_card(serde_json::json!({
                "id": id, "name": name, "lang": "en", "set": "x", "collector_number": "1",
                "layout": "normal", "type_line": "Creature"
            }))
        };
        let api = Has(vec![
            card("a", "Captain Hanno"),
            card("b", "Sea Scout // Sea Captain"),
        ]);
        let ask = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let r = released(
            &s,
            &api,
            &ask(&["captain hanno", "Captain", "Sea Scout", "Captain Hanno"]),
        )
        .await
        .unwrap();
        let seen: Vec<_> = r.iter().map(|(n, c)| (n.as_str(), c.id.as_str())).collect();
        assert_eq!(seen, [("captain hanno", "a"), ("Sea Scout", "b")]);
    }

    #[test]
    fn the_summary_says_what_is_not_understood() {
        let mut sheet = own_card::parse("Hanno 1GWU\nLegendary Creature — Merfolk\n3/4");
        let r = own_card_summary(sheet.clone());
        assert_eq!((r.mana_value, r.color_identity.len()), (4.0, 3));
        assert_eq!(r.faces[0].cost.as_deref(), Some("{1}{G}{W}{U}"));
        sheet.faces[0].mana_cost = "one".into();
        sheet.faces[0].type_line = "Something".into();
        let r = own_card_summary(sheet);
        assert_eq!((&r.faces[0].cost, &r.faces[0].type_line), (&None, &None));
    }
}

/// Live test: `TAPETE_OCR_DATOS=<folder with models/> TAPETE_OCR_IMG=<images, separated by commas>
/// cargo test --lib own_cards::live_tests -- --ignored --nocapture`.
#[cfg(test)]
mod live_tests {
    use super::*;

    #[test]
    #[ignore]
    fn a_photo_fills_in_the_sheet() {
        let data = std::path::PathBuf::from(std::env::var("TAPETE_OCR_DATOS").unwrap());
        for path in std::env::var("TAPETE_OCR_IMG").unwrap().split(',') {
            let img = tapete_core::imaging::decode::decode(&std::fs::read(path).unwrap()).unwrap();
            let read = crate::ocr::read_card(&data, &img).unwrap();
            for l in &read.lines {
                println!("{:.3} {:.3} {:.3} {}", l.x, l.y, l.height, l.text);
            }
            println!("{path}\n{:#?}", from_read(&read.lines).faces[0]);
        }
    }
}
