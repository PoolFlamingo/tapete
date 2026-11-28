//! **"Design the deck"**: drafts in bulk (Phase 6, step 6.1 of the 2.0 plan). For each Scryfall or
//! linked custom card **without a design**, a draft with the chosen collection, the Scryfall art as
//! a placeholder and its number from the deck order. The copies of a card share the design.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};

use proxy_core::design::model::{CardDesign, Collection, DesignLang};
use proxy_core::model::DeckCard;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use ts_rs::TS;

use super::{art, draft, preview};
use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DesignProgressEvent {
    pub job_id: u32,
    pub done: u32,
    pub total: u32,
    /// The card already with its draft; `None` if it was skipped or failed.
    pub card: Option<DeckCard>,
    /// This card could not be prepared (the rest are still processed).
    pub failed: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DesignDoneEvent {
    pub job_id: u32,
    pub error: Option<AppError>,
}

/// The draft of a card, with the Scryfall art on each printed face.
async fn draft_for(
    st: &AppState,
    card: &DeckCard,
    id: &str,
    collection_data: Option<&Collection>,
    used: &[String],
    lang: DesignLang,
) -> AppResult<CardDesign> {
    let api = st.scryfall.clone();
    let en = draft::full_card(&st.db, api.as_ref(), id).await?;
    let data = draft::full_data(&st.db, api.as_ref(), &en, lang).await?;
    let mut d = draft::assemble_draft(card, data, collection_data, used).design;
    draft::fill_texts(&mut d, lang);
    for i in 0..d.faces.len() {
        // Adventure and flip share the card art; split, Fuse, Rooms and Aftermath each keep their
        // own part (`from_scryfall`); the melded card of a meld does not have its art here.
        if d.card.meld_top.is_some() && i == 1 {
            continue;
        }
        match art::from_scryfall(st, id, i).await {
            Ok(a) => {
                if let Some(f) = d.faces.get_mut(i) {
                    f.art = Some(a);
                }
            }
            Err(e) if matches!(e.code, ErrorCode::Network | ErrorCode::RateLimited) => {
                return Err(e)
            }
            Err(_) => {}
        }
    }
    Ok(d)
}

/// Makes the drafts in order and reports each card.
pub async fn make_drafts(
    app: &AppHandle,
    job_id: u32,
    cards: Vec<DeckCard>,
    mut used: Vec<String>,
    collection_data: Option<Collection>,
    lang: DesignLang,
    cancelled: &AtomicBool,
) -> AppResult<()> {
    let st = app.state::<AppState>();
    let total = cards.len() as u32;
    let mut finished: HashMap<String, CardDesign> = HashMap::new();
    for (i, card) in cards.into_iter().enumerate() {
        if cancelled.load(Ordering::SeqCst) {
            return Err(AppError::new(ErrorCode::Cancelled));
        }
        let id = draft::linked_scryfall_id(&card).map(String::from);
        let outcome: AppResult<Option<DeckCard>> = match (&card.design, id) {
            (None, Some(id)) => {
                let d = match finished.get(&id) {
                    Some(d) => Ok(d.clone()),
                    None => draft_for(&st, &card, &id, collection_data.as_ref(), &used, lang).await,
                };
                match d {
                    Ok(d) => {
                        if let std::collections::hash_map::Entry::Vacant(v) = finished.entry(id) {
                            used.push(d.footer.number.clone());
                            v.insert(d.clone());
                        }
                        let app2 = app.clone();
                        tauri::async_runtime::spawn_blocking(move || {
                            preview::apply(&app2.state::<AppState>(), &card, &d, lang)
                        })
                        .await
                        .map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))?
                        .map(Some)
                    }
                    Err(e) => Err(e),
                }
            }
            // Already designed, or custom and not linked: not touched.
            _ => Ok(None),
        };
        let (card, failed) = match outcome {
            Ok(c) => (c, false),
            // Without network, or with Scryfall asking to slow down, there is no point in going on
            // card by card.
            Err(e) if matches!(e.code, ErrorCode::Network | ErrorCode::RateLimited) => {
                return Err(e)
            }
            Err(e) => {
                tracing::warn!(codigo = ?e.code, "could not make the draft");
                (None, true)
            }
        };
        let _ = app.emit(
            "design://progress",
            DesignProgressEvent {
                job_id,
                done: i as u32 + 1,
                total,
                card,
                failed,
            },
        );
    }
    Ok(())
}
